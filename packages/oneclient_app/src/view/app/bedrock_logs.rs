use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use freya::prelude::*;
use freya::router::RouterContext;
use oneclient_bedrock::{bedrock_session_snapshot, stop_bedrock_instance};
use oneclient_cluster::logs::parse_level;
use oneclient_core::LogLevel;

use crate::components::{
    Button, Icon, IconType, LogViewer, Segment, SegmentedControl, TextInput, open_folder_button,
};
use crate::hooks::{spawn_launch_bedrock_instance, use_dispatch};
use crate::i18n::{t, tf};
use crate::launcher::{off_ui, state};
use crate::routes::Route;
use crate::theme::{colors, rounded, text_size};
use crate::ui::border_all_color;
use crate::view::app::cluster::logs::LevelFilter;

const SIDE_PADDING: f32 = 40.;
const TOP_PADDING: f32 = 96.;

#[derive(PartialEq)]
pub struct BedrockLogs {
    pub instance_id: String,
}

impl Component for BedrockLogs {
    fn render(&self) -> impl IntoElement {
        let dispatch = use_dispatch();
        let initial = bedrock_session_snapshot(&self.instance_id);

        let mut instance_name = use_state(|| {
            initial
                .as_ref()
                .map(|s| s.instance_name.clone())
                .unwrap_or_else(|| self.instance_id.clone())
        });
        let mut backend = use_state(|| {
            initial
                .as_ref()
                .map(|s| s.backend.clone())
                .unwrap_or_default()
        });
        let mut running = use_state(|| initial.as_ref().is_some_and(|s| s.running));
        let mut pid = use_state(|| initial.as_ref().and_then(|s| s.pid));
        let mut exit_code = use_state(|| initial.as_ref().and_then(|s| s.exit_code));
        let mut log_folder = use_state(|| {
            initial
                .as_ref()
                .and_then(|s| s.log_path.parent().map(PathBuf::from))
        });
        let mut lines = use_state(|| {
            Arc::new(
                initial
                    .as_ref()
                    .map(|s| s.lines.iter().cloned().map(Arc::<str>::from).collect())
                    .unwrap_or_else(Vec::new),
            )
        });

        let search = use_state(String::new);
        let level = use_state(|| LevelFilter::All);
        let search_id = use_a11y();
        let mut poll_task = use_state(|| None::<OwnedTaskHandle>);

        use_side_effect_with_deps(&self.instance_id, move |id| {
            let id = id.clone();
            let handle = spawn(async move {
                let id_meta = id.clone();
                if let Ok((resolved_name, folder, hist)) = off_ui(async move {
                    let st = state().map_err(|e| e.to_string())?;
                    let folder = st.bedrock.instances_dir().join(&id_meta).join(".levilauncher");
                    let resolved_name = st
                        .bedrock
                        .get_instance(&id_meta)
                        .await
                        .map(|inst| inst.meta.name)
                        .unwrap_or_else(|_| id_meta.clone());

                    let mut hist = Vec::<String>::new();
                    for fname in ["last-launch.log", "uwp-shim.log"] {
                        let path = folder.join(fname);
                        if let Ok(text) = std::fs::read_to_string(&path)
                            && !text.is_empty()
                        {
                            if fname == "uwp-shim.log" && !hist.is_empty() {
                                hist.push("--- uwp-shim.log ---".to_string());
                            }
                            hist.extend(text.lines().map(ToString::to_string));
                        }
                    }
                    Ok::<_, String>((resolved_name, folder, hist))
                })
                .await
                {
                    instance_name.set_if_modified(resolved_name);
                    log_folder.set_if_modified(Some(folder));
                    if bedrock_session_snapshot(&id).is_none() && !hist.is_empty() {
                        lines.set(Arc::new(hist.into_iter().map(Arc::<str>::from).collect()));
                    }
                }

                let mut last_rev = u64::MAX;
                loop {
                    if let Some(snap) = bedrock_session_snapshot(&id)
                        && snap.revision != last_rev
                    {
                        last_rev = snap.revision;
                        instance_name.set_if_modified(snap.instance_name);
                        backend.set_if_modified(snap.backend);
                        running.set_if_modified(snap.running);
                        pid.set_if_modified(snap.pid);
                        exit_code.set_if_modified(snap.exit_code);
                        if let Some(parent) = snap.log_path.parent() {
                            log_folder.set_if_modified(Some(parent.to_path_buf()));
                        }
                        lines.set(Arc::new(
                            snap.lines.into_iter().map(Arc::<str>::from).collect(),
                        ));
                    }
                    tokio::time::sleep(Duration::from_millis(150)).await;
                }
            });
            poll_task.set(Some(handle.owned()));
        });

        let cur_name = instance_name.read().clone();
        let cur_backend = backend.read().clone();
        let is_running = *running.read();
        let cur_pid = *pid.read();
        let cur_exit = *exit_code.read();
        let cur_folder = log_folder.read().clone();

        let all_lines = lines.read().clone();
        let search_val = search.read().clone();
        let level_val = *level.read();
        let visible_lines = filter_lines(&all_lines, &search_val, level_val);
        let has_lines = !all_lines.is_empty();

        let status_label = if is_running {
            t("oneclient.bedrock.logs.running").to_string()
        } else {
            t("oneclient.bedrock.logs.stopped").to_string()
        };
        let mut status_parts = vec![status_label];
        if !cur_backend.is_empty() {
            status_parts.push(cur_backend);
        }
        if let Some(p) = cur_pid {
            status_parts.push(format!("PID {p}"));
        }
        if !is_running && let Some(code) = cur_exit {
            status_parts.push(format!("exit {code}"));
        }
        let status_summary = status_parts.join("  •  ");

        let stop_id = self.instance_id.clone();
        let relaunch_id = self.instance_id.clone();
        let relaunch_name = cur_name.clone();
        let relaunch_dispatch = dispatch.clone();

        let filter_controls = rect()
            .horizontal()
            .width(Size::fill())
            .cross_align(Alignment::Center)
            .content(Content::Flex)
            .spacing(10.)
            .child(
                rect().width(Size::flex(1.0)).child(
                    TextInput::new(search)
                        .a11y_id(search_id)
                        .enabled(has_lines)
                        .placeholder(t("oneclient.bedrock.logs.search"))
                        .leading(
                            Icon::new(IconType::SearchMd)
                                .size(15.)
                                .color(colors::fg_secondary())
                                .into_element(),
                        ),
                ),
            )
            .child(
                SegmentedControl::new(level)
                    .no_tint()
                    .disabled(!has_lines)
                    .segments(
                        [
                            LevelFilter::All,
                            LevelFilter::Error,
                            LevelFilter::Warn,
                            LevelFilter::Info,
                            LevelFilter::Debug,
                        ]
                        .into_iter()
                        .map(|f| Segment::new(f).label(f.label())),
                    ),
            );

        rect()
            .vertical()
            .width(Size::fill())
            .height(Size::fill())
            .content(Content::Flex)
            .padding(Gaps::new(TOP_PADDING, SIDE_PADDING, 24., SIDE_PADDING))
            .spacing(14.)
            .child(
                rect()
                    .horizontal()
                    .width(Size::fill())
                    .cross_align(Alignment::Center)
                    .main_align(Alignment::SpaceBetween)
                    .spacing(12.)
                    .child(
                        rect()
                            .horizontal()
                            .cross_align(Alignment::Center)
                            .spacing(12.)
                            .child(
                                Button::new()
                                    .secondary()
                                    .small()
                                    .on_press(|_| {
                                        let router = RouterContext::get();
                                        if router.can_go_back() {
                                            router.go_back();
                                        } else {
                                            let _ = router.push(Route::BedrockHub {});
                                        }
                                    })
                                    .child(Icon::new(IconType::ArrowLeft).size(14.))
                                    .text(t("oneclient.bedrock.logs.back")),
                            )
                            .child(
                                rect()
                                    .vertical()
                                    .spacing(2.)
                                    .child(
                                        label()
                                            .text(tf("oneclient.bedrock.logs.title", &[&cur_name]))
                                            .font_size(text_size(20.))
                                            .font_weight(FontWeight::BOLD)
                                            .color(colors::fg_primary()),
                                    )
                                    .child(
                                        rect()
                                            .horizontal()
                                            .cross_align(Alignment::Center)
                                            .spacing(8.)
                                            .child(
                                                rect()
                                                    .width(Size::px(8.))
                                                    .height(Size::px(8.))
                                                    .corner_radius(rounded(99.))
                                                    .background(if is_running {
                                                        colors::brand()
                                                    } else {
                                                        colors::fg_secondary()
                                                    }),
                                            )
                                            .child(
                                                label()
                                                    .text(status_summary)
                                                    .font_size(text_size(12.))
                                                    .color(colors::fg_secondary()),
                                            ),
                                    ),
                            ),
                    )
                    .child(
                        rect()
                            .horizontal()
                            .cross_align(Alignment::Center)
                            .spacing(8.)
                            .child(
                                Button::new()
                                    .danger()
                                    .small()
                                    .disabled(!is_running)
                                    .on_press(move |_| {
                                        let id = stop_id.clone();
                                        spawn_in_window(async move {
                                            let _ = off_ui(async move {
                                                stop_bedrock_instance(&id).await
                                            })
                                            .await;
                                        });
                                    })
                                    .child(Icon::new(IconType::Square).size(13.))
                                    .text(t("oneclient.bedrock.logs.stop")),
                            )
                            .child(
                                Button::new()
                                    .primary()
                                    .small()
                                    .disabled(is_running)
                                    .on_press(move |_| {
                                        spawn_launch_bedrock_instance(
                                            relaunch_dispatch.clone(),
                                            relaunch_id.clone(),
                                            relaunch_name.clone(),
                                        );
                                    })
                                    .child(Icon::new(IconType::Play).size(13.))
                                    .text(t("oneclient.bedrock.logs.relaunch")),
                            )
                            .maybe_child(cur_folder.map(open_folder_button)),
                    ),
            )
            .child(
                rect()
                    .width(Size::fill())
                    .height(Size::flex(1.0))
                    .overflow(Overflow::Clip)
                    .corner_radius(rounded(12.))
                    .border(border_all_color(1., colors::component_border()))
                    .child(if has_lines {
                        LogViewer::new("", visible_lines)
                            .streaming(is_running)
                            .actions(filter_controls)
                            .into_element()
                    } else {
                        rect()
                            .width(Size::fill())
                            .height(Size::fill())
                            .background(colors::page_elevated())
                            .center()
                            .child(
                                label()
                                    .text(t("oneclient.bedrock.logs.empty"))
                                    .font_size(text_size(14.))
                                    .color(colors::fg_secondary()),
                            )
                            .into_element()
                    }),
            )
    }
}

fn filter_lines(
    lines: &Arc<Vec<Arc<str>>>,
    search: &str,
    level: LevelFilter,
) -> Arc<Vec<Arc<str>>> {
    let needle = search.trim().to_ascii_lowercase();
    if needle.is_empty() && level == LevelFilter::All {
        return Arc::clone(lines);
    }

    let mut carried = LogLevel::Info;
    let mut out = Vec::with_capacity(lines.len());
    for line in lines.iter() {
        let lvl = parse_level(line).unwrap_or(carried);
        carried = lvl;

        let level_ok = match level {
            LevelFilter::All => true,
            LevelFilter::Error => {
                matches!(lvl, LogLevel::Error | LogLevel::Fatal)
                    || line.contains("[launcher] Launch failed")
            }
            LevelFilter::Warn => matches!(lvl, LogLevel::Warn),
            LevelFilter::Info => matches!(lvl, LogLevel::Info),
            LevelFilter::Debug => matches!(lvl, LogLevel::Debug | LogLevel::Trace),
        };
        if !level_ok {
            continue;
        }
        if !needle.is_empty() && !line.to_ascii_lowercase().contains(&needle) {
            continue;
        }
        out.push(Arc::clone(line));
    }
    Arc::new(out)
}
