-- All application writes use a trusted server endpoint and a verified Auth user ID.
create schema pocketmic;
revoke all on schema pocketmic from public, anon, authenticated;
create table pocketmic.sessions (
  id uuid primary key default gen_random_uuid(),
  desktop_id uuid not null references auth.users on delete cascade,
  phone_id uuid references auth.users on delete cascade,
  desktop_name text not null,
  phone_name text,
  token_hash text unique,
  code_hash text unique,
  state text not null default 'waiting' check (state in ('waiting','pending','approved','rejected','revoked')),
  generation integer not null default 1,
  topic uuid not null unique default gen_random_uuid(),
  relay_only boolean not null default false,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  expires_at timestamptz not null,
  desktop_seen timestamptz,
  phone_seen timestamptz,
  check (phone_id is null or desktop_id <> phone_id)
);
create index sessions_desktop on pocketmic.sessions(desktop_id, expires_at);
create index sessions_expiry on pocketmic.sessions(expires_at);
create table pocketmic.rate_buckets (
  scope text not null,
  bucket bigint not null,
  hits integer not null,
  primary key (scope, bucket)
);
alter table pocketmic.sessions enable row level security;
alter table pocketmic.rate_buckets enable row level security;

create function public.pm_rate(p_scope text, p_limit integer, p_seconds integer)
returns boolean language sql security definer set search_path = '' as $$
  with hit as (
    insert into pocketmic.rate_buckets(scope,bucket,hits)
    values (p_scope, floor(extract(epoch from now()) / p_seconds)::bigint * p_seconds, 1)
    on conflict (scope,bucket) do update set hits = least(pocketmic.rate_buckets.hits + 1, p_limit + 1)
    returning hits
  )
  select hits <= p_limit from hit
$$;
revoke all on function public.pm_rate(text,integer,integer) from public, anon, authenticated;
grant execute on function public.pm_rate(text,integer,integer) to service_role;

create function pocketmic.snapshot(s pocketmic.sessions) returns jsonb
language sql stable set search_path = '' as $$
  select jsonb_strip_nulls(jsonb_build_object(
    'id', s.id, 'state', case when s.expires_at <= now() then 'expired' else s.state end,
    'generation', s.generation, 'topic', case when s.state = 'approved' and s.expires_at > now() then 'pm:' || s.topic::text end,
    'desktopName', s.desktop_name, 'phoneName', s.phone_name, 'relayOnly', s.relay_only, 'expiresAt', s.expires_at
  ))
$$;

create function public.pm_session(
  p_action text, p_actor uuid, p_id uuid default null, p_hash text default null,
  p_code_hash text default null, p_name text default null, p_seconds integer default 180,
  p_max integer default 100, p_relay_only boolean default false, p_generation integer default null
) returns jsonb language plpgsql security definer set search_path = '' as $$
declare s pocketmic.sessions;
begin
  if p_action = 'create' then
    perform pg_advisory_xact_lock(492510880);
    update pocketmic.sessions set state='revoked', topic=gen_random_uuid(), token_hash=null, code_hash=null, updated_at=now()
      where desktop_id=p_actor and expires_at > now() and state in ('waiting','pending','approved');
    if (select count(*) from pocketmic.sessions where expires_at > now() and state in ('waiting','pending','approved')) >= p_max then
      raise exception 'capacity' using errcode='P0001';
    end if;
    insert into pocketmic.sessions(desktop_id, desktop_name, token_hash, code_hash, expires_at, relay_only)
      values (p_actor, p_name, p_hash, p_code_hash, now()+make_interval(secs=>p_seconds), p_relay_only)
      returning * into s;
  elsif p_action = 'redeem' then
    update pocketmic.sessions set phone_id=p_actor, phone_name=p_name, state='pending',
      token_hash=null, code_hash=null, updated_at=now(), phone_seen=now()
      where state='waiting' and expires_at > now() and desktop_id<>p_actor
        and (token_hash=p_hash or code_hash=p_code_hash)
      returning * into s;
  else
    select * into s from pocketmic.sessions where id=p_id and (desktop_id=p_actor or phone_id=p_actor) for update;
    if not found then return null; end if;
    if p_action = 'revoke' and s.state in ('waiting','pending','approved') then
      update pocketmic.sessions set state='revoked', topic=gen_random_uuid(), token_hash=null, code_hash=null, updated_at=now()
        where id=s.id returning * into s;
    elsif s.expires_at > now() then
      if p_action = 'approve' and s.desktop_id=p_actor and s.state='pending' then
        update pocketmic.sessions set state='approved', expires_at=now()+make_interval(secs=>p_seconds),
          updated_at=now(), desktop_seen=now(), phone_seen=now() where id=s.id returning * into s;
      elsif p_action = 'reject' and s.desktop_id=p_actor and s.state='pending' then
        update pocketmic.sessions set state='rejected', updated_at=now() where id=s.id returning * into s;
      elsif p_action = 'reconnect' and s.phone_id=p_actor and s.state='approved' and s.generation=p_generation then
        update pocketmic.sessions set generation=generation+1, topic=gen_random_uuid(), updated_at=now(),
          phone_seen=now() where id=s.id returning * into s;
      elsif p_action = 'heartbeat' and s.state='approved' then
        if least(s.desktop_seen,s.phone_seen) < now()-interval '55 seconds' then
          update pocketmic.sessions set state='revoked', topic=gen_random_uuid(), updated_at=now()
            where id=s.id returning * into s;
        elsif s.desktop_id=p_actor and s.desktop_seen < now()-interval '4 seconds' then
          update pocketmic.sessions set desktop_seen=now() where id=s.id returning * into s;
        elsif s.phone_id=p_actor and s.phone_seen < now()-interval '4 seconds' then
          update pocketmic.sessions set phone_seen=now() where id=s.id returning * into s;
        end if;
      elsif p_action = 'ice' and s.state='approved' and s.generation=p_generation
        and least(s.desktop_seen,s.phone_seen) >= now()-interval '55 seconds' then
        return pocketmic.snapshot(s);
      elsif p_action <> 'heartbeat' then
        return null;
      end if;
    elsif p_action <> 'heartbeat' then
      return null;
    end if;
  end if;
  if s.id is null then return null; end if;
  return pocketmic.snapshot(s);
end
$$;
revoke all on function public.pm_session(text,uuid,uuid,text,text,text,integer,integer,boolean,integer)
  from public, anon, authenticated;
grant execute on function public.pm_session(text,uuid,uuid,text,text,text,integer,integer,boolean,integer) to service_role;

-- Realtime evaluates this on private-channel joins and when a token changes.
create function public.pm_can_signal(p_topic text)
returns boolean language sql security definer stable set search_path = '' as $$
  select exists (select 1 from pocketmic.sessions s where 'pm:' || s.topic::text = p_topic
    and s.state='approved' and s.expires_at > now()
    and least(s.desktop_seen,s.phone_seen) >= now()-interval '55 seconds'
    and (s.desktop_id=(select auth.uid()) or s.phone_id=(select auth.uid())))
$$;
revoke all on function public.pm_can_signal(text) from public, anon, authenticated;
grant execute on function public.pm_can_signal(text) to authenticated;
create policy pm_signal_read on realtime.messages for select to authenticated
  using (extension = 'broadcast' and (select public.pm_can_signal(realtime.topic())));
create policy pm_signal_send on realtime.messages for insert to authenticated
  with check (extension = 'broadcast' and (select public.pm_can_signal(realtime.topic())));

create function public.pm_cleanup() returns void language plpgsql security definer set search_path = '' as $$
begin
  delete from pocketmic.sessions where expires_at < now()-interval '1 day';
  delete from pocketmic.rate_buckets where bucket < extract(epoch from now()-interval '1 day');
end
$$;
revoke all on function public.pm_cleanup() from public, anon, authenticated;
grant execute on function public.pm_cleanup() to service_role;
