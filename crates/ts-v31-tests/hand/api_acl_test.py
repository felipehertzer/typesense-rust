"""Hand edits of the api_acl_test draft: (test, old, new), or (test, None, port) for a whole test."""

# `APIAcl::instance()` is each test's own ACL; the 4-argument `is_allowed` is `is_allowed_req`.
CPP_RULES = [
    (r"auto& acl = APIAcl::instance\(\);", "auto acl = make_acl();"),
    (r"acl\.is_allowed\(([^;]*?),\s*(true|false)\)\)", r"acl.is_allowed_req(\1, \2))"),
]
RS_RULES = [
    (r"make_acl\(\)", "acl()"),
    (r"is_allowed\(([^,;]+), ([^,;]+), (allowed_src_ips)\)", r"is_allowed(\1, \2, &\3)"),
    (r"is_allowed_req\(([^,;]+), ([^,;]+), (allowed_src_ips), ", r"is_allowed_req(\1, \2, &\3, "),
]
EDITS = []
