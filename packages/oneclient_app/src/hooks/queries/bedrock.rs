use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use freya::prelude::{EventHandler, spawn_in_window};
use freya::query::{QueriesStorage, Query, QueryCapability, UseQuery, use_query};
use oneclient_bedrock::{
    BedrockCatalogVersion, BedrockChannel, BedrockInstance, BedrockPackageType,
    XodusProgressCallback, XodusProgressEvent,
};
use uuid::Uuid;

use crate::components::IconType;
use crate::hooks::Actions;
use crate::i18n::{t, tf};
use crate::launcher::off_ui;

const BEDROCK_CATALOG_STALE: Duration = Duration::from_secs(10 * 60);

pub fn make_bedrock_progress_callback(
    events: oneclient_events::EventBus,
    progress_id: Uuid,
    actions: Actions,
    title: String,
) -> XodusProgressCallback {
    let (notice_tx, mut notice_rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let notice_title = title.clone();
    spawn_in_window(async move {
        while let Some(msg) = notice_rx.recv().await {
            actions
                .notify(&notice_title)
                .body(msg)
                .icon(IconType::InfoCircle)
                .toast_only()
                .send();
        }
    });

    Arc::new(move |event| match event {
        XodusProgressEvent::Stage(msg) => {
            events.progress(progress_id, format!("{title}: {msg}"), 0, 100);
        }
        XodusProgressEvent::Download {
            done_bytes,
            total_bytes,
            label,
        } => {
            let done_mib = done_bytes as f64 / (1024.0 * 1024.0);
            let total_mib = total_bytes as f64 / (1024.0 * 1024.0);
            events.progress(
                progress_id,
                format!("{title} \u{b7} {label} ({done_mib:.1} / {total_mib:.1} MiB)"),
                done_bytes,
                total_bytes.max(1),
            );
        }
        XodusProgressEvent::Notice(msg) => {
            let _ = notice_tx.send(msg);
        }
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BedrockStoreSessionQuery;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BedrockStoreSessionKeys;

impl QueryCapability for BedrockStoreSessionQuery {
    type Ok = bool;
    type Err = String;
    type Keys = BedrockStoreSessionKeys;

    async fn run(&self, _keys: &Self::Keys) -> Result<Self::Ok, Self::Err> {
        if !cfg!(target_os = "linux") {
            return Ok(false);
        }
        let state = crate::launcher::state().map_err(|e| e.to_string())?;
        Ok(off_ui(async move { state.bedrock.xodus_signed_in() }).await)
    }
}

pub fn use_bedrock_store_signed_in() -> UseQuery<BedrockStoreSessionQuery> {
    use_query(Query::new(
        BedrockStoreSessionKeys,
        BedrockStoreSessionQuery,
    ))
}

pub fn bedrock_store_signed_in(query: &UseQuery<BedrockStoreSessionQuery>) -> bool {
    super::state::settled_or_loading(query).unwrap_or(false)
}

pub async fn invalidate_bedrock_store_session() {
    QueriesStorage::<BedrockStoreSessionQuery>::invalidate_all().await;
}

static REQUESTED_BEDROCK_INSTANCE: Mutex<Option<String>> = Mutex::new(None);

pub fn request_bedrock_instance(id: String) {
    if let Ok(mut guard) = REQUESTED_BEDROCK_INSTANCE.lock() {
        *guard = Some(id);
    }
}

pub fn take_requested_bedrock_instance() -> Option<String> {
    REQUESTED_BEDROCK_INSTANCE
        .lock()
        .ok()
        .and_then(|mut guard| guard.take())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BedrockInstancesQuery;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BedrockInstancesKeys;

impl QueryCapability for BedrockInstancesQuery {
    type Ok = Vec<BedrockInstance>;
    type Err = String;
    type Keys = BedrockInstancesKeys;

    async fn run(&self, _keys: &Self::Keys) -> Result<Self::Ok, Self::Err> {
        let state = crate::launcher::state().map_err(|e| e.to_string())?;
        off_ui(async move {
            state
                .bedrock
                .list_instances()
                .await
                .map_err(|e| e.to_string())
        })
        .await
    }
}

pub fn use_bedrock_instances() -> UseQuery<BedrockInstancesQuery> {
    use_query(Query::new(BedrockInstancesKeys, BedrockInstancesQuery))
}

pub fn bedrock_instances(query: &UseQuery<BedrockInstancesQuery>) -> Option<Vec<BedrockInstance>> {
    super::state::settled_or_loading(query)
}

pub async fn invalidate_bedrock_instances() {
    QueriesStorage::<BedrockInstancesQuery>::invalidate_all().await;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BedrockCatalogQuery;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BedrockCatalogKeys {
    pub enabled: bool,
}

impl QueryCapability for BedrockCatalogQuery {
    type Ok = Arc<[BedrockCatalogVersion]>;
    type Err = String;
    type Keys = BedrockCatalogKeys;

    async fn run(&self, keys: &Self::Keys) -> Result<Self::Ok, Self::Err> {
        if !keys.enabled {
            return Ok(Arc::from([]));
        }
        let state = crate::launcher::state().map_err(|e| e.to_string())?;
        off_ui(async move {
            state
                .bedrock
                .fetch_all_catalog_versions_checked()
                .await
                .map(Arc::from)
                .map_err(|e| e.to_string())
        })
        .await
    }
}

pub fn use_bedrock_catalog(enabled: bool) -> UseQuery<BedrockCatalogQuery> {
    use_query(
        Query::new(BedrockCatalogKeys { enabled }, BedrockCatalogQuery)
            .stale_time(BEDROCK_CATALOG_STALE),
    )
}

pub fn bedrock_catalog(
    query: &UseQuery<BedrockCatalogQuery>,
) -> Option<Arc<[BedrockCatalogVersion]>> {
    super::state::settled_or_loading(query)
}

pub async fn invalidate_bedrock_catalog() {
    QueriesStorage::<BedrockCatalogQuery>::invalidate_all().await;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BedrockCreateSource {
    Catalog(BedrockCatalogVersion),
    LocalFile {
        path: PathBuf,
        version: String,
        channel: BedrockChannel,
    },
    Empty {
        version: String,
        channel: BedrockChannel,
        package_type: BedrockPackageType,
    },
}

pub fn spawn_create_bedrock_instance(
    actions: Actions,
    name: String,
    source: BedrockCreateSource,
    enable_isolation: bool,
    on_created: Option<EventHandler<String>>,
) {
    let is_catalog = matches!(&source, BedrockCreateSource::Catalog(_));
    let events = actions.events();
    let progress_id = Uuid::new_v4();
    let progress_cb = match &source {
        BedrockCreateSource::Catalog(entry) => {
            let label = tf(
                "oneclient.bedrock.notify.downloading_body",
                &[&name, &entry.version],
            );
            events.progress(progress_id, label, 0, 100);
            Some(make_bedrock_progress_callback(
                events.clone(),
                progress_id,
                actions.clone(),
                t("oneclient.bedrock.notify.downloading_title").to_string(),
            ))
        }
        BedrockCreateSource::LocalFile { .. } => {
            actions
                .notify(t("oneclient.bedrock.notify.extracting_title"))
                .body(tf("oneclient.bedrock.notify.extracting_body", &[&name]))
                .icon(IconType::FolderDownload)
                .send();
            None
        }
        BedrockCreateSource::Empty { .. } => None,
    };

    spawn_in_window(async move {
        let name_work = name.clone();
        let res = off_ui(async move {
            let state = crate::launcher::state().map_err(|e| e.to_string())?;
            let mut inst = match source {
                BedrockCreateSource::Catalog(entry) => state
                    .bedrock
                    .install_catalog_version_with_progress(&entry, Some(&name_work), progress_cb)
                    .await
                    .map_err(|e| e.to_string())?,
                BedrockCreateSource::LocalFile {
                    path,
                    version,
                    channel,
                } => state
                    .bedrock
                    .install_from_file(&name_work, &version, channel, &path)
                    .await
                    .map_err(|e| e.to_string())?,
                BedrockCreateSource::Empty {
                    version,
                    channel,
                    package_type,
                } => state
                    .bedrock
                    .create_instance(&name_work, &version, channel, package_type)
                    .await
                    .map_err(|e| e.to_string())?,
            };
            if inst.meta.enable_isolation != enable_isolation {
                inst.meta.enable_isolation = enable_isolation;
                state
                    .bedrock
                    .update_meta(&inst.id, &inst.meta)
                    .await
                    .map_err(|e| e.to_string())?;
            }
            Ok::<_, String>(inst)
        })
        .await;

        if is_catalog {
            invalidate_bedrock_store_session().await;
        }

        match res {
            Ok(inst) => {
                invalidate_bedrock_instances().await;
                let created_body = tf(
                    "oneclient.bedrock.notify.created_body",
                    &[&inst.meta.name, &inst.meta.game_version],
                );
                if is_catalog {
                    events.finish_progress(
                        progress_id,
                        t("oneclient.bedrock.notify.created_title"),
                        created_body,
                    );
                } else {
                    actions
                        .notify(t("oneclient.bedrock.notify.created_title"))
                        .body(created_body)
                        .icon(IconType::CheckCircle)
                        .send();
                }
                if let Some(cb) = on_created {
                    cb.call(inst.id);
                }
            }
            Err(err) => {
                if is_catalog {
                    events.fail_progress(
                        progress_id,
                        t("oneclient.bedrock.notify.create_failed"),
                        err,
                    );
                } else {
                    actions
                        .notify(t("oneclient.bedrock.notify.create_failed"))
                        .body(err)
                        .error()
                        .send();
                }
            }
        }
    });
}

pub fn spawn_launch_bedrock_instance(actions: Actions, id: String, name: String) {
    let open_log = crate::launcher::state()
        .map(|st| st.settings.read().open_game_log_on_launch)
        .unwrap_or(true);
    if open_log {
        let router = freya::router::RouterContext::get();
        let already_there = matches!(
            router.current::<crate::routes::Route>(),
            crate::routes::Route::BedrockLogs { ref instance_id } if instance_id == &id
        );
        if !already_there {
            let _ = router.push(crate::routes::Route::BedrockLogs {
                instance_id: id.clone(),
            });
        }
    }

    spawn_in_window(async move {
        if let Ok(st) = crate::launcher::state() {
            if cfg!(target_os = "linux")
                && oneclient_bedrock::gdk_linux::find_gdk_proton(st.bedrock.data_root()).is_none()
            {
                actions
                    .notify(t("oneclient.bedrock.notify.preparing_runtime_title"))
                    .body(t("oneclient.bedrock.notify.preparing_runtime_body"))
                    .icon(IconType::DownloadCloud02)
                    .send();
            }
        }
        let res = off_ui(async move {
            let state = crate::launcher::state().map_err(|e| e.to_string())?;
            let xbl_auth = if cfg!(target_os = "linux") {
                match state.bedrock.get_instance(&id).await {
                    Ok(inst) if inst.meta.package_type == BedrockPackageType::Uwp => {
                        match state.auth.acquire_xbox_live_bundle().await {
                            Ok(Some(bundle)) => Some(oneclient_bedrock::UwpXblAuthConfig {
                                xbl_user_token: bundle.xbl_user_token,
                                xsts_token: bundle.xsts_token,
                                user_hash: bundle.user_hash,
                                xuid: bundle.xuid,
                                gamertag: bundle.gamertag,
                                age_group: bundle.age_group,
                                privileges: bundle.privileges,
                            }),
                            Ok(None) => None,
                            Err(err) => {
                                tracing::warn!(
                                    instance = %id,
                                    "failed to acquire Xbox Live sign-in bundle for Bedrock UWP launch: {err:#}"
                                );
                                None
                            }
                        }
                    }
                    _ => None,
                }
            } else {
                None
            };
            state
                .bedrock
                .launch_with_xbl_auth(&id, xbl_auth)
                .await
                .map_err(|e| e.to_string())
        })
        .await;

        match res {
            Ok(outcome) => {
                actions
                    .notify(t("oneclient.bedrock.notify.launched_title"))
                    .body(tf(
                        "oneclient.bedrock.notify.launched_body",
                        &[&name, &outcome.backend],
                    ))
                    .icon(IconType::Play)
                    .send();
            }
            Err(err) => {
                actions
                    .notify(t("oneclient.bedrock.notify.launch_failed"))
                    .body(err)
                    .error()
                    .send();
            }
        }
    });
}

pub fn spawn_download_bedrock_into_instance(
    actions: Actions,
    id: String,
    name: String,
    entry: BedrockCatalogVersion,
) {
    let events = actions.events();
    let progress_id = Uuid::new_v4();
    events.progress(
        progress_id,
        tf(
            "oneclient.bedrock.notify.downloading_body",
            &[&name, &entry.version],
        ),
        0,
        100,
    );
    let progress_cb = make_bedrock_progress_callback(
        events.clone(),
        progress_id,
        actions,
        t("oneclient.bedrock.notify.downloading_title").to_string(),
    );

    spawn_in_window(async move {
        let res = off_ui(async move {
            let state = crate::launcher::state().map_err(|e| e.to_string())?;
            state
                .bedrock
                .download_catalog_into_instance_with_progress(&id, &entry, Some(progress_cb))
                .await
                .map_err(|e| e.to_string())
        })
        .await;

        invalidate_bedrock_store_session().await;

        match res {
            Ok(inst) => {
                invalidate_bedrock_instances().await;
                events.finish_progress(
                    progress_id,
                    t("oneclient.bedrock.notify.installed_title"),
                    tf(
                        "oneclient.bedrock.notify.installed_body",
                        &[&inst.meta.name],
                    ),
                );
            }
            Err(err) => {
                events.fail_progress(
                    progress_id,
                    t("oneclient.bedrock.notify.install_failed"),
                    err,
                );
            }
        }
    });
}

pub fn spawn_bedrock_store_signin(actions: Actions, on_done: Option<EventHandler<()>>) {
    actions
        .notify(t("oneclient.bedrock.notify.store_signing_in_title"))
        .body(t("oneclient.bedrock.notify.store_signing_in_body"))
        .icon(IconType::Key01)
        .toast_only()
        .send();

    let (notice_tx, mut notice_rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let notice_actions = actions.clone();
    spawn_in_window(async move {
        while let Some(msg) = notice_rx.recv().await {
            notice_actions
                .notify(t("oneclient.bedrock.notify.store_signing_in_title"))
                .body(msg)
                .icon(IconType::InfoCircle)
                .toast_only()
                .send();
        }
    });
    let progress_cb: XodusProgressCallback = Arc::new(move |ev| {
        if let XodusProgressEvent::Notice(msg) = ev {
            let _ = notice_tx.send(msg);
        }
    });

    spawn_in_window(async move {
        let res = off_ui(async move {
            let state = crate::launcher::state().map_err(|e| e.to_string())?;
            state
                .bedrock
                .xodus_sign_in_with_progress(Some(progress_cb))
                .await
                .map_err(|e| e.to_string())
        })
        .await;

        invalidate_bedrock_store_session().await;

        match res {
            Ok(()) => {
                actions
                    .notify(t("oneclient.bedrock.notify.store_signed_in_title"))
                    .body(t("oneclient.bedrock.notify.store_signed_in_body"))
                    .icon(IconType::Check)
                    .toast_only()
                    .send();
                if let Some(cb) = on_done {
                    cb.call(());
                }
            }
            Err(err) => {
                actions
                    .notify(t("oneclient.bedrock.notify.store_signin_failed"))
                    .body(err)
                    .error()
                    .send();
            }
        }
    });
}

pub fn spawn_bedrock_store_signout(actions: Actions, on_done: Option<EventHandler<()>>) {
    spawn_in_window(async move {
        let _ = off_ui(async move {
            if let Ok(state) = crate::launcher::state() {
                let _ = state.bedrock.xodus_sign_out().await;
            }
        })
        .await;
        invalidate_bedrock_store_session().await;
        actions
            .notify(t("oneclient.bedrock.notify.store_signed_out"))
            .toast_only()
            .send();
        if let Some(cb) = on_done {
            cb.call(());
        }
    });
}

pub fn spawn_install_bedrock_package(
    actions: Actions,
    id: String,
    name: String,
    package_file: PathBuf,
) {
    spawn_in_window(async move {
        let progress_handle = actions
            .notify(t("oneclient.bedrock.notify.extracting_title"))
            .body(tf("oneclient.bedrock.notify.extracting_body", &[&name]))
            .icon(IconType::DownloadCloud02);
        progress_handle.send();

        let res = off_ui(async move {
            let state = crate::launcher::state().map_err(|e| e.to_string())?;
            state
                .bedrock
                .install_file_into_instance(&id, &package_file)
                .await
                .map_err(|e| e.to_string())
        })
        .await;

        match res {
            Ok(inst) => {
                invalidate_bedrock_instances().await;
                actions
                    .notify(t("oneclient.bedrock.notify.installed_title"))
                    .body(tf(
                        "oneclient.bedrock.notify.installed_body",
                        &[&inst.meta.name],
                    ))
                    .icon(IconType::Check)
                    .send();
            }
            Err(err) => {
                actions
                    .notify(t("oneclient.bedrock.notify.install_failed"))
                    .body(err)
                    .error()
                    .send();
            }
        }
    });
}
