# nilk-mcp

An [MCP](https://modelcontextprotocol.io) client for [Nilk](https://nilk.dev)
apps: connect to an MCP server over Streamable HTTP, list and call its tools,
and read its resources and prompts.

```rust
use nilk_mcp::McpClient;
use serde_json::json;

let client = McpClient::connect("https://mcp.example.com/mcp").await?;

for tool in client.list_tools().await? {
    println!("{}", tool.name);
}

let result = client.call_tool("greet", json!({ "name": "Ada" })).await?;
println!("{}", result.content[0].as_text().unwrap_or(""));
```

`McpClient` is cheap to clone, so you can provide it as a context and reach it
from any component. For servers that need a bearer token, connect with
`McpClient::connect_with_token(url, &token)`.

## Features

| Feature | What it adds |
|---|---|
| `hooks` | `use_mcp_client(url)` and `use_mcp_tools(client)` for components |
| `oauth` | Sign-in in the system browser (Custom Tabs on Android, `ASWebAuthenticationSession` on iOS), for the OAuth 2.1 + PKCE helpers in `nilk_mcp::oauth` |
| `secure-storage` | `nilk_mcp::token_store`: keeps each server's token in the platform's secure store |

The OAuth helpers themselves (`oauth::discover`, `PkceParams`, `auth_url`,
`exchange_code`, `refresh`) are always available. Tokens never appear in logs
or `Debug` output.

TLS is rustls with the Mozilla roots, as in `nilk-http`, so it works the same
on every platform.

See the [nilk-mcp guide](https://nilk.dev/docs/nilk-mcp) for resources,
prompts, tool-change notifications and error handling.
