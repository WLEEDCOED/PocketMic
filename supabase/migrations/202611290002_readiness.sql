-- Cheap readiness check scoped to the role used by the PocketMic backend.
create function public.pm_health()
returns boolean language sql stable set search_path = '' as $$
  select pg_catalog.to_regprocedure('public.pm_session(text,uuid,uuid,text,text,text,integer,integer,boolean,integer)') is not null
    and pg_catalog.to_regprocedure('public.pm_rate(text,integer,integer)') is not null
    and (
      select count(*) = 2
      from pg_catalog.pg_policies
      where schemaname = 'realtime' and tablename = 'messages'
        and policyname in ('pm_signal_read', 'pm_signal_send')
    )
    and exists (
      select 1
      from pg_catalog.pg_class as relation
      join pg_catalog.pg_namespace as ns on ns.oid = relation.relnamespace
      where ns.nspname = 'realtime' and relation.relname = 'messages' and relation.relrowsecurity
    );
$$;
revoke all on function public.pm_health() from public, anon, authenticated;
grant execute on function public.pm_health() to service_role;
