//! MCP tool explorer (#115).
//!
//! Enter a server URL, connect, browse tools, fill in arguments, call a
//! tool and see the result — all on Android and iOS.

use nilk::prelude::*;
use nilk_mcp::hooks::{McpClientState, use_mcp_client, use_mcp_tools};
use nilk_mcp::{McpClient, Tool};
use serde_json::{Map, Value};

// ---------------------------------------------------------------------------
// Screen enum — no PartialEq needed; Tool and McpClient don't implement it
// ---------------------------------------------------------------------------

#[derive(Clone)]
enum Screen {
    Home,
    Tools { url: String },
    Call { url: String, tool: Tool },
}

// ---------------------------------------------------------------------------
// Styles
// ---------------------------------------------------------------------------

fn title_style() -> TextStyle {
    TextStyle::new().font_size(22).font_weight(FontWeight::BOLD)
}

fn subtitle_style() -> TextStyle {
    TextStyle::new()
        .font_size(14)
        .color(Color::new(0xFF75_7575))
}

fn error_style() -> TextStyle {
    TextStyle::new().font_size(14).color(Colors::RED)
}

fn result_style() -> TextStyle {
    TextStyle::new().font_size(13).font_family("monospace")
}

/// A card, in light or dark mode. The tool names and results on it take
/// the system theme's text color, so the card follows the system's mode
/// too, or they would be white on white in dark mode (#207).
pub fn card_for(scheme: ColorScheme) -> BoxDecoration {
    BoxDecoration::new()
        .color(scheme.pick(Colors::WHITE, Color::new(0xFF2C_2C2E)))
        .border_radius(BorderRadius::circular(12))
        .box_shadow([BoxShadow::new()
            .color(Color::new(0x1A00_0000))
            .offset(Offset::new(0, 2))
            .blur_radius(8)])
}

fn card() -> BoxDecoration {
    card_for(use_color_scheme())
}

// ---------------------------------------------------------------------------
// App root
// ---------------------------------------------------------------------------

#[component]
pub fn App() -> Widget {
    let screen = use_signal(|| Screen::Home);

    match screen() {
        Screen::Home => ui! {
            HomeScreen(on_connect: move |url| screen.set(Screen::Tools { url }))
        },
        Screen::Tools { url } => {
            let url2 = url.clone();
            ui! {
                ToolListScreen(
                    url: url.clone(),
                    on_back: move |_| screen.set(Screen::Home),
                    on_select: move |tool| screen.set(Screen::Call { url: url2.clone(), tool }),
                )
            }
        }
        Screen::Call { url, tool } => {
            let url2 = url.clone();
            ui! {
                CallToolScreen(
                    url: url.clone(),
                    tool: tool.clone(),
                    on_back: move |_| screen.set(Screen::Tools { url: url2.clone() }),
                )
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Home — URL entry
// ---------------------------------------------------------------------------

#[component]
pub fn HomeScreen(on_connect: EventHandler<String>) -> Widget {
    let url = use_signal(String::new);
    let can_connect = !url().is_empty();
    let connect = move |to: &EventHandler<String>| {
        let u = url.peek();
        if !u.is_empty() {
            to.call(u);
        }
    };
    let on_key = {
        let to = on_connect.clone();
        move |_: String| connect(&to)
    };
    let on_button =
        can_connect.then(|| EventHandler::new(move |_: PressEvent| connect(&on_connect)));

    ui! {
        SafeArea(child: SingleChildScrollView(
            padding: EdgeInsets::all(24),
            child: Column(
                cross_axis_alignment: CrossAxisAlignment::Stretch,
                spacing: 16,
                children: [
                    Text("MCP Explorer", style: title_style(), text_align: TextAlign::Center),
                    Text(
                        "Enter a Streamable HTTP MCP server URL to browse its tools.",
                        style: subtitle_style(),
                        text_align: TextAlign::Center,
                    ),
                    SizedBox(height: 8),
                    TextField(
                        value: url(),
                        on_changed: move |s| url.set(s),
                        on_submitted: on_key,
                        keyboard_type: TextInputType::Url,
                        text_input_action: TextInputAction::Go,
                        decoration: InputDecoration::new()
                            .hint_text("https://mcp.example.com/mcp"),
                    ),
                    Button(label: "Connect", on_pressed: on_button),
                ],
            ),
        ))
    }
}

// ---------------------------------------------------------------------------
// Tool list — connects and lists tools
// ---------------------------------------------------------------------------

#[component]
pub fn ToolListScreen(
    url: String,
    on_back: EventHandler<PressEvent>,
    on_select: EventHandler<Tool>,
) -> Widget {
    match use_mcp_client(&url) {
        McpClientState::Connecting => ui! {
            SafeArea(child: Center(child: Column(spacing: 12, children: [
                Text("Connecting…"),
            ])))
        },
        McpClientState::NeedsSignIn => ui! {
            SafeArea(child: Center(child: Column(spacing: 16, children: [
                Text("Sign in required", style: title_style()),
                Text(
                    "This server requires OAuth. Sign-in support coming soon.",
                    style: subtitle_style(),
                    text_align: TextAlign::Center,
                ),
                Button(label: "Back", on_pressed: move |_| on_back.call(PressEvent)),
            ])))
        },
        McpClientState::Failed(e) => ui! {
            SafeArea(child: Center(child: Column(spacing: 16, children: [
                Text("Connection failed", style: title_style()),
                Text(format!("{e}"), style: error_style(), text_align: TextAlign::Center),
                Button(label: "Back", on_pressed: move |_| on_back.call(PressEvent)),
            ])))
        },
        McpClientState::Connected(client) => {
            provide_context(client.clone());
            ui! {
                ConnectedToolList(
                    client: client,
                    on_back: move |e| on_back.call(e),
                    on_select: move |t| on_select.call(t),
                )
            }
        }
    }
}

#[component]
fn ConnectedToolList(
    client: McpClient,
    on_back: EventHandler<PressEvent>,
    on_select: EventHandler<Tool>,
) -> Widget {
    let tools = use_mcp_tools(client);
    let count = tools.len();

    // Build cards outside ui! so we can clone on_select per item.
    let cards: Vec<Widget> = tools
        .iter()
        .map(|tool| {
            let tool = tool.clone();
            let handler = on_select.clone();
            ui! {
                ToolCard(
                    tool: tool.clone(),
                    key: tool.name.clone(),
                    on_tap: move |_| handler.call(tool.clone()),
                )
            }
        })
        .collect();

    ui! {
        SafeArea(child: Column(
            cross_axis_alignment: CrossAxisAlignment::Stretch,
            children: [
                Padding(
                    padding: EdgeInsets::symmetric(16, 12),
                    child: Row(children: [
                        GestureDetector(
                            on_tap: move |_| on_back.call(PressEvent),
                            child: Padding(
                                padding: EdgeInsets::only(0, 0, 16, 0),
                                child: Text("←", style: title_style()),
                            ),
                        ),
                        Expanded(child: Text(
                            format!("{count} tool{}", if count == 1 { "" } else { "s" }),
                            style: title_style(),
                        )),
                    ]),
                ),
                if tools.is_empty() {
                    Expanded(child: Center(child: Text("Loading tools…")))
                } else {
                    Expanded(child: SingleChildScrollView(
                        padding: EdgeInsets::symmetric(16, 0),
                        child: Column(
                            cross_axis_alignment: CrossAxisAlignment::Stretch,
                            spacing: 10,
                            children: cards,
                        ),
                    ))
                },
            ],
        ))
    }
}

#[component]
fn ToolCard(tool: Tool, on_tap: EventHandler<PressEvent>) -> Widget {
    let desc = tool
        .description
        .clone()
        .unwrap_or_else(|| "No description.".into());
    ui! {
        GestureDetector(
            on_tap: move |_| on_tap.call(PressEvent),
            child: Container(
                decoration: card(),
                padding: EdgeInsets::all(16),
                child: Column(
                    cross_axis_alignment: CrossAxisAlignment::Stretch,
                    spacing: 4,
                    children: [
                        Text(tool.name.clone(), style: title_style().font_size(16)),
                        Text(desc, style: subtitle_style()),
                    ],
                ),
            ),
        )
    }
}

// ---------------------------------------------------------------------------
// Call tool — fill in args, call, show result
// ---------------------------------------------------------------------------

/// Extract parameter names and whether each is required from the JSON Schema.
fn param_names(schema: &Value) -> Vec<(String, bool)> {
    let Some(props) = schema.pointer("/properties").and_then(Value::as_object) else {
        return Vec::new();
    };
    let required: Vec<&str> = schema
        .pointer("/required")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
        .unwrap_or_default();
    props
        .keys()
        .map(|k| (k.clone(), required.contains(&k.as_str())))
        .collect()
}

#[component]
pub fn CallToolScreen(url: String, tool: Tool, on_back: EventHandler<PressEvent>) -> Widget {
    let params = param_names(&tool.input_schema);
    // Single signal holding one string value per parameter.
    let values: Signal<Vec<String>> = use_signal(|| params.iter().map(|_| String::new()).collect());
    let result: Signal<Option<String>> = use_signal(|| None);
    let calling = use_signal(|| false);

    let desc = tool
        .description
        .clone()
        .unwrap_or_else(|| "No description.".into());

    let do_call = {
        let params = params.clone();
        let client_url = url.clone();
        let tool_name = tool.name.clone();
        move |_: PressEvent| {
            if calling.peek() {
                return;
            }
            calling.set(true);
            result.set(None);

            let mut args = Map::new();
            let vals = values.peek();
            for ((name, _), val) in params.iter().zip(vals.iter()) {
                args.insert(name.clone(), Value::String(val.clone()));
            }
            drop(vals);

            let url2 = client_url.clone();
            let name2 = tool_name.clone();
            spawn_then(
                async move {
                    McpClient::connect(&url2)
                        .await?
                        .call_tool(&name2, Value::Object(args))
                        .await
                },
                move |res| {
                    calling.set(false);
                    match res {
                        Ok(r) => {
                            let text = r
                                .content
                                .iter()
                                .filter_map(|c| c.as_text())
                                .collect::<Vec<_>>()
                                .join("\n");
                            result.set(Some(if r.is_error {
                                format!("Error:\n{text}")
                            } else {
                                text
                            }));
                        }
                        Err(e) => result.set(Some(format!("Failed: {e}"))),
                    }
                },
            );
        }
    };

    ui! {
        SafeArea(child: SingleChildScrollView(
            padding: EdgeInsets::all(16),
            child: Column(
                cross_axis_alignment: CrossAxisAlignment::Stretch,
                spacing: 16,
                children: [
                    Row(children: [
                        GestureDetector(
                            on_tap: move |_| on_back.call(PressEvent),
                            child: Padding(
                                padding: EdgeInsets::only(0, 0, 16, 0),
                                child: Text("←", style: title_style()),
                            ),
                        ),
                        Expanded(child: Text(tool.name.clone(), style: title_style())),
                    ]),
                    Text(desc, style: subtitle_style()),
                    for (idx, (name, required)) in params.iter().enumerate() {
                        Column(
                            cross_axis_alignment: CrossAxisAlignment::Stretch,
                            spacing: 4,
                            key: name.clone(),
                            children: [
                                Text(
                                    if *required { format!("{name} *") } else { name.clone() },
                                    style: subtitle_style().font_weight(FontWeight::W600),
                                ),
                                TextField(
                                    value: values.with(|v| v.get(idx).cloned().unwrap_or_default()),
                                    on_changed: move |s| values.update(|v| {
                                        if let Some(slot) = v.get_mut(idx) { *slot = s; }
                                    }),
                                    decoration: InputDecoration::new().hint_text(name.clone()),
                                ),
                            ],
                        )
                    },
                    Button(
                        label: if calling() { "Calling…" } else { "Call tool" },
                        on_pressed: (!calling()).then(|| EventHandler::new(do_call.clone())),
                    ),
                    if let Some(output) = result() {
                        Container(
                            decoration: card(),
                            padding: EdgeInsets::all(12),
                            child: Text(output, style: result_style()),
                        )
                    },
                ],
            ),
        ))
    }
}

#[cfg(target_os = "android")]
nilk_android::export_app!(App);

#[cfg(target_os = "ios")]
nilk_ios::export_app!(App);
