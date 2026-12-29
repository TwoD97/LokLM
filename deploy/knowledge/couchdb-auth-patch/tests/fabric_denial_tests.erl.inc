
-ifdef(TEST).
-include_lib("eunit/include/eunit.hrl").

security_denial_result_test_() ->
    Forbidden = {forbidden, <<"You are not a db or server admin.">>},
    Unauthorized = {unauthorized, <<"Authentication required.">>},
    Full = #shard{range = [0, 16#ffffffff]},
    Partial = #shard{range = [0, 100]},
    [
        ?_assertEqual(Forbidden, security_set_result(#acc{
            num_workers = 2, finished = [], security_denials = [{a, Forbidden}, {b, Forbidden}]
        })),
        ?_assertEqual(Unauthorized, security_set_result(#acc{
            num_workers = 2, finished = [], security_denials = [{a, Unauthorized}, {b, Unauthorized}]
        })),
        ?_assertEqual({error, no_majority}, security_set_result(#acc{
            num_workers = 2, finished = [], security_denials = [{a, Forbidden}]
        })),
        ?_assertEqual({error, no_majority}, security_set_result(#acc{
            num_workers = 2, finished = [], security_denials = [{a, Forbidden}, {b, Unauthorized}]
        })),
        ?_assertEqual({error, no_majority}, security_set_result(#acc{
            num_workers = 2, finished = [], security_denials = [
                {a, Forbidden}, {b, {forbidden, <<"Different denial">>}}
            ]
        })),
        ?_assertEqual({error, no_majority}, security_set_result(#acc{
            num_workers = 2, finished = [Full], security_denials = [{b, Forbidden}]
        })),
        ?_assertEqual({error, no_majority}, security_set_result(#acc{
            num_workers = 2, finished = [], security_denials = []
        })),
        ?_assertEqual({error, no_majority}, security_set_result(#acc{
            num_workers = 0, finished = [], security_denials = []
        })),
        ?_assertEqual(ok, security_set_result(#acc{
            num_workers = 1, finished = [Full], security_denials = []
        })),
        ?_assertEqual({error, no_ring}, security_set_result(#acc{
            num_workers = 1, finished = [Partial], security_denials = []
        })),
        ?_assertEqual([{a, Forbidden}], record_security_denial(
            Forbidden, a, record_security_denial(Forbidden, a, [])
        )),
        ?_assertEqual([], record_security_denial({error, timeout}, a, [])),
        ?_assertEqual([], record_security_denial({bad_request, <<"Invalid roles">>}, a, []))
    ].
-endif.
