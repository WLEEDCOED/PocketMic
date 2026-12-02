begin;
create extension if not exists pgtap with schema extensions;
select plan(11);
insert into auth.users(id, is_anonymous) values
 ('00000000-0000-4000-8000-000000000001',true),
 ('00000000-0000-4000-8000-000000000002',true),
 ('00000000-0000-4000-8000-000000000003',true);
select is(public.pm_session('create','00000000-0000-4000-8000-000000000001',
 p_hash=>'qr',p_code_hash=>'manual',p_name=>'Desktop')->>'state','waiting','session created');
select is(public.pm_session('redeem','00000000-0000-4000-8000-000000000003',p_hash=>'other',p_name=>'Other'),null::jsonb,'invalid token');
select is(public.pm_session('redeem','00000000-0000-4000-8000-000000000002',p_hash=>'qr',p_name=>'Phone')->>'state','pending','valid token');
select is(public.pm_session('redeem','00000000-0000-4000-8000-000000000003',p_code_hash=>'manual',p_name=>'Other'),null::jsonb,'alternate token also consumed');
select is(public.pm_session('approve','00000000-0000-4000-8000-000000000002',
 (select id from pocketmic.sessions where desktop_name='Desktop')),null::jsonb,'phone cannot approve');
select is(public.pm_session('approve','00000000-0000-4000-8000-000000000001',
 (select id from pocketmic.sessions where desktop_name='Desktop'))->>'state','approved','desktop approves');
select is(public.pm_session('heartbeat','00000000-0000-4000-8000-000000000003',
 (select id from pocketmic.sessions where desktop_name='Desktop')),null::jsonb,'unrelated user cannot read');
select is(public.pm_session('reconnect','00000000-0000-4000-8000-000000000002',
 (select id from pocketmic.sessions where desktop_name='Desktop'),p_generation=>1)->>'generation','2','reconnect rotates generation');
select is(public.pm_session('ice','00000000-0000-4000-8000-000000000002',
 (select id from pocketmic.sessions where desktop_name='Desktop'),p_generation=>1),null::jsonb,'old generation cannot get TURN');
select is(public.pm_session('revoke','00000000-0000-4000-8000-000000000001',
 (select id from pocketmic.sessions where desktop_name='Desktop'))->>'state','revoked','desktop can revoke');
select is(public.pm_session('ice','00000000-0000-4000-8000-000000000002',
 (select id from pocketmic.sessions where desktop_name='Desktop'),p_generation=>2),null::jsonb,'revoked phone cannot get TURN');
select * from finish();
rollback;
