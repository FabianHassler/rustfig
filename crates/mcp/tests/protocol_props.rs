#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Arbitrary protocol input must never panic the server.

use proptest::prelude::*;
use rustfig_mcp::Server;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]
    #[test]
    fn random_lines(line in "[ -~]{0,400}") {
        let mut s = Server::new();
        let _ = s.handle_line(&line);
    }

    #[test]
    fn random_tool_calls(name in "rustfig_(execute|commands|render|document|x)", cmd in "[a-z_.]{0,20}", n in -1e12f64..1e12) {
        let mut s = Server::new();
        let msg = serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": {"command": cmd, "params": {"x": n, "y": n, "width": n, "height": n, "dpi": n}}}});
        let r = s.handle(&msg).unwrap();
        prop_assert!(r.get("result").is_some());
    }

    #[test]
    fn random_command_lists(cmds in proptest::collection::vec(("[a-z_.]{0,20}", -1e12f64..1e12), 0..8), junk in "[ -~]{0,20}") {
        let mut s = Server::new();
        let mut list: Vec<serde_json::Value> = cmds
            .iter()
            .map(|(c, n)| serde_json::json!({"command": c, "params": {"x": n, "y": n, "width": n, "height": n, "r": n}}))
            .collect();
        list.push(serde_json::json!(junk));
        let msg = serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "rustfig_execute", "arguments": {"commands": list}}});
        let r = s.handle(&msg).unwrap();
        prop_assert!(r.get("result").is_some());
    }

    #[test]
    fn random_bytes_never_end_the_server(bytes in proptest::collection::vec(any::<u8>(), 0..400)) {
        // Whatever arrives, the stream is served to its end, and a request after it is answered.
        let mut input = bytes;
        input.extend_from_slice(b"\n{\"id\":7,\"method\":\"ping\"}\n");
        let mut out = Vec::new();
        Server::new().serve(&input[..], &mut out).unwrap();
        prop_assert!(String::from_utf8(out).unwrap().contains("\"id\":7"));
    }
}
