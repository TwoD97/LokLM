
security_read(Url) ->
    {ok, 200, _, Body} = test_request:get(Url ++ "/_security", [?AUTH]),
    ?JSON_DECODE(Body).

security_update_body(Url) ->
    {Props} = security_read(Url),
    jiffy:encode({lists:keystore(<<"loklm_regression">>, 1, Props,
        {<<"loklm_regression">>, true})}).

should_deny_member_security_update([Url, _]) ->
    ?_test(begin
        Before = security_read(Url),
        {ok, 403, _, Body} = test_request:put(Url ++ "/_security",
            [?CONTENT_JSON, ?TEST_MEMBER_AUTH], security_update_body(Url)),
        {Error} = ?JSON_DECODE(Body),
        ?assertEqual(<<"forbidden">>, couch_util:get_value(<<"error">>, Error)),
        ?assertEqual(Before, security_read(Url))
    end).

should_deny_anonymous_security_update([Url, _]) ->
    ?_test(begin
        Before = security_read(Url),
        {ok, 401, _, _} = test_request:put(Url ++ "/_security",
            [?CONTENT_JSON], security_update_body(Url)),
        ?assertEqual(Before, security_read(Url))
    end).

security_update_succeeds(Url, Auth) ->
    Body = security_update_body(Url),
    {ok, 200, _, _} = test_request:put(Url ++ "/_security", [?CONTENT_JSON, Auth], Body),
    ?assertEqual(?JSON_DECODE(Body), security_read(Url)).

should_allow_server_admin_security_update([Url, _]) ->
    ?_test(security_update_succeeds(Url, ?AUTH)).

should_allow_role_db_admin_security_update([Url, _]) ->
    ?_test(security_update_succeeds(Url, ?TEST_ADMIN_AUTH)).

should_allow_named_db_admin_security_update([Url, _]) ->
    ?_test(begin
        {Props} = security_read(Url),
        Named = {lists:keystore(<<"admins">>, 1, Props, {<<"admins">>, {[
            {<<"names">>, [<<?TEST_ADMIN>>]}, {<<"roles">>, []}
        ]}})},
        {ok, 200, _, _} = test_request:put(Url ++ "/_security",
            [?CONTENT_JSON, ?AUTH], jiffy:encode(Named)),
        security_update_succeeds(Url, ?TEST_ADMIN_AUTH)
    end).
