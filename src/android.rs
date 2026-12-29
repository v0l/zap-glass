use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, anyhow, bail};
use async_trait::async_trait;
use jni::objects::{JClass, JObject, JObjectArray, JString, JValue};
use jni::refs::Global;
use jni::{Env, EnvUnowned, JavaVM, jni_sig, jni_str};
use nostr::key::PublicKey;

use crate::picker::{Kind, PickingFile};
use crate::signer::{IntentBridge, Nip55Request};
use crate::vault::SecretStore;
use crate::video_file::{self, VideoInfo};

struct Glue {
    context: Global<JObject<'static>>,
    vault: Global<JClass<'static>>,
    signer: Global<JClass<'static>>,
    clipboard: Global<JClass<'static>>,
    picker: Global<JClass<'static>>,
    video: Global<JClass<'static>>,
    files: String,
}

static GLUE: OnceLock<Glue> = OnceLock::new();

fn glue() -> Result<&'static Glue> {
    GLUE.get()
        .ok_or_else(|| anyhow!("the Android glue was not started by the application class"))
}

static ACTIVITY: OnceLock<Global<JObject<'static>>> = OnceLock::new();

#[allow(unsafe_code)]
pub fn keep_activity(app: &winit::platform::android::activity::AndroidApp) -> Result<()> {
    let raw = app.activity_as_ptr();
    let activity = with_env(|env| {
        let local = unsafe { JObject::from_raw(env, raw.cast()) };
        env.new_global_ref(&local)
    })?;
    let _ = ACTIVITY.set(activity);
    Ok(())
}

#[allow(unsafe_code)]
pub fn use_context_without_activity() -> Result<()> {
    static DONE: OnceLock<()> = OnceLock::new();
    let g = glue()?;
    let vm = JavaVM::singleton().map_err(|e| anyhow!("no Java VM: {e}"))?;
    DONE.get_or_init(|| {
        // SAFETY: the VM and the application context live as long as the process, and
        // no activity starts in an instrumentation run to set them a second time.
        unsafe {
            ndk_context::initialize_android_context(
                vm.get_raw().cast(),
                g.context.as_obj().as_raw().cast(),
            )
        }
    });
    Ok(())
}

pub fn move_to_back() -> Result<()> {
    let activity = ACTIVITY.get().context("no activity was kept")?;
    let moved = with_env(|env| {
        env.call_method(
            activity,
            jni_str!("moveTaskToBack"),
            jni_sig!("(Z)Z"),
            &[JValue::Bool(true)],
        )?
        .z()
    })?;
    tracing::info!(moved, "moved the task to the back");
    Ok(())
}

pub fn files_dir() -> Result<std::path::PathBuf> {
    Ok(std::path::PathBuf::from(&glue()?.files))
}

fn with_env<T>(f: impl FnOnce(&mut Env) -> jni::errors::Result<T>) -> Result<T> {
    let vm = JavaVM::singleton().map_err(|e| anyhow!("no Java VM: {e}"))?;
    vm.attach_current_thread(|env| f(env))
        .map_err(|e| anyhow!("java call failed: {e}"))
}

fn text(env: &mut Env, obj: JObject) -> jni::errors::Result<Option<String>> {
    if obj.is_null() {
        return Ok(None);
    }
    let s = env.cast_local::<JString>(obj)?;
    Ok(Some(s.try_to_string(env)?))
}

pub fn set_clipboard(text: &str) -> Result<()> {
    let g = glue()?;
    let raw = with_env(|env| {
        let value = JString::from_str(env, text)?;
        let out = env
            .call_static_method(
                &g.clipboard,
                jni_str!("set"),
                jni_sig!("(Landroid/content/Context;Ljava/lang/String;)Ljava/lang/String;"),
                &[JValue::Object(&g.context), JValue::Object(&value)],
            )?
            .l()?;
        string(env, out)
    })?;
    crate::bridge::reply(&raw).map(drop)
}

fn string(env: &mut Env, obj: JObject) -> jni::errors::Result<String> {
    Ok(text(env, obj)?.unwrap_or_default())
}

fn cache_dir() -> Result<std::path::PathBuf> {
    let g = glue()?;
    let path = with_env(|env| {
        let dir = env
            .call_method(
                &g.context,
                jni_str!("getCacheDir"),
                jni_sig!("()Ljava/io/File;"),
                &[],
            )?
            .l()?;
        let path = env
            .call_method(
                &dir,
                jni_str!("getAbsolutePath"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        string(env, path)
    })?;
    Ok(std::path::PathBuf::from(path))
}

fn choose_blocking(kind: Kind) -> Result<Option<std::path::PathBuf>> {
    let g = glue()?;
    let dir = crate::picker::fresh_dir(&cache_dir()?, kind)?;
    let types = match kind {
        Kind::Picture => "image/png,image/jpeg,image/webp",
        Kind::Video => "video/*",
    };
    let raw = with_env(|env| {
        let types = JString::from_str(env, types)?;
        let dir = JString::from_str(env, dir.to_string_lossy())?;
        let out = env
            .call_static_method(
                &g.picker,
                jni_str!("pick"),
                jni_sig!("(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;"),
                &[
                    JValue::Object(&g.context),
                    JValue::Object(&types),
                    JValue::Object(&dir),
                ],
            )?
            .l()?;
        string(env, out)
    })?;
    crate::picker::from_report(&raw)
}

pub fn choose_file(kind: Kind) -> PickingFile {
    Box::pin(async move {
        tokio::task::spawn_blocking(move || choose_blocking(kind))
            .await
            .context("picker task")?
    })
}

pub fn probe_video(source: &str) -> Result<VideoInfo> {
    let g = glue()?;
    let raw = with_env(|env| {
        let source = JString::from_str(env, source)?;
        let out = env
            .call_static_method(
                &g.video,
                jni_str!("probe"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
                &[JValue::Object(&source)],
            )?
            .l()?;
        string(env, out)
    })?;
    video_file::from_report(&raw).context("that video cannot be read")
}

pub fn video_poster(source: &str, quality: u8) -> Result<Vec<u8>> {
    let g = glue()?;
    let at = probe_video(source)?
        .duration
        .map(video_file::poster_time)
        .unwrap_or_default();
    let target = cache_dir()?.join(format!(
        "poster-{}.jpg",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let raw = with_env(|env| {
        let source = JString::from_str(env, source)?;
        let out_path = JString::from_str(env, target.to_string_lossy())?;
        let out = env
            .call_static_method(
                &g.video,
                jni_str!("poster"),
                jni_sig!("(Ljava/lang/String;Ljava/lang/String;JI)Ljava/lang/String;"),
                &[
                    JValue::Object(&source),
                    JValue::Object(&out_path),
                    JValue::Long(at.as_micros() as i64),
                    JValue::Int(i32::from(quality)),
                ],
            )?
            .l()?;
        string(env, out)
    })?;
    let out = crate::bridge::reply(&raw)
        .context("that video cannot be decoded")
        .and_then(|_| std::fs::read(&target).context("read the thumbnail"));
    if let Err(e) = std::fs::remove_file(&target)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!("the thumbnail file was not removed: {e}");
    }
    out
}

pub struct KeystoreStore;

impl KeystoreStore {
    fn check_name(account: &str) -> Result<()> {
        if account.is_empty()
            || !account
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            bail!("bad account name");
        }
        Ok(())
    }
}

impl SecretStore for KeystoreStore {
    fn name(&self) -> &'static str {
        "android keystore"
    }

    fn get(&self, account: &str) -> Result<Option<String>> {
        Self::check_name(account)?;
        let g = glue()?;
        with_env(|env| {
            let name = JString::from_str(env, account)?;
            let out = env
                .call_static_method(
                    &g.vault,
                    jni_str!("get"),
                    jni_sig!("(Landroid/content/Context;Ljava/lang/String;)Ljava/lang/String;"),
                    &[JValue::Object(&g.context), JValue::Object(&name)],
                )?
                .l()?;
            text(env, out)
        })
        .context("keystore read")
    }

    fn set(&self, account: &str, secret: &str) -> Result<()> {
        Self::check_name(account)?;
        let g = glue()?;
        with_env(|env| {
            let name = JString::from_str(env, account)?;
            let value = JString::from_str(env, secret)?;
            env.call_static_method(
                &g.vault,
                jni_str!("put"),
                jni_sig!("(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)V"),
                &[
                    JValue::Object(&g.context),
                    JValue::Object(&name),
                    JValue::Object(&value),
                ],
            )?;
            Ok(())
        })
        .context("keystore write")
    }

    fn delete(&self, account: &str) -> Result<()> {
        Self::check_name(account)?;
        let g = glue()?;
        with_env(|env| {
            let name = JString::from_str(env, account)?;
            env.call_static_method(
                &g.vault,
                jni_str!("delete"),
                jni_sig!("(Landroid/content/Context;Ljava/lang/String;)V"),
                &[JValue::Object(&g.context), JValue::Object(&name)],
            )?;
            Ok(())
        })
        .context("keystore delete")
    }
}

pub struct AndroidBridge {
    package: Mutex<String>,
    timeout: Duration,
}

impl AndroidBridge {
    pub fn new(package: &str, timeout: Duration) -> Self {
        Self {
            package: Mutex::new(package.to_string()),
            timeout,
        }
    }

    pub fn package(&self) -> String {
        self.package.lock().map(|p| p.clone()).unwrap_or_default()
    }

    fn call_blocking(
        &self,
        request: Nip55Request,
        payload: &str,
        peer: Option<&PublicKey>,
        current_user: Option<&PublicKey>,
    ) -> Result<String> {
        let g = glue()?;
        let wanted = self.package();
        let started = Instant::now();
        tracing::info!(op = request.kind(), package = %wanted, "nip55 request");
        let raw = with_env(|env| {
            let wanted = JString::from_str(env, &wanted)?;
            let kind = JString::from_str(env, request.kind())?;
            let body = JString::from_str(env, payload)?;
            let user = JString::from_str(env, current_user.map(|k| k.to_hex()).unwrap_or_default())?;
            let other = JString::from_str(env, peer.map(|k| k.to_hex()).unwrap_or_default())?;
            let out = env
                .call_static_method(
                    &g.signer,
                    jni_str!("request"),
                    jni_sig!("(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;J)Ljava/lang/String;"),
                    &[
                        JValue::Object(&g.context),
                        JValue::Object(&wanted),
                        JValue::Object(&kind),
                        JValue::Object(&body),
                        JValue::Object(&user),
                        JValue::Object(&other),
                        JValue::Long(self.timeout.as_secs() as i64),
                    ],
                )?
                .l()?;
            text(env, out)
        })?
        .ok_or_else(|| anyhow!("the signer bridge returned nothing"))?;
        let reply = parse_reply(&raw);
        tracing::info!(
            op = request.kind(),
            ok = reply.is_ok(),
            elapsed_ms = started.elapsed().as_millis() as u64,
            "nip55 reply"
        );
        let reply = reply?;
        if let Ok(mut p) = self.package.lock()
            && !reply.package.is_empty()
        {
            *p = reply.package.clone();
        }
        Ok(reply.value)
    }
}

pub struct Reply {
    pub package: String,
    pub value: String,
}

pub fn parse_reply(raw: &str) -> Result<Reply> {
    let v = crate::bridge::reply(raw)?;
    let field = |name: &str| v.get(name).and_then(|x| x.as_str()).map(str::to_string);
    if field("rejected").is_some() {
        bail!("the signer app rejected the request");
    }
    let value = field("event")
        .or_else(|| field("result"))
        .or_else(|| field("signature"))
        .ok_or_else(|| anyhow!("the signer app returned no result"))?;
    Ok(Reply {
        package: field("package").unwrap_or_default(),
        value,
    })
}

#[async_trait]
impl IntentBridge for std::sync::Arc<AndroidBridge> {
    async fn call(
        &self,
        request: Nip55Request,
        payload: &str,
        peer: Option<&PublicKey>,
        current_user: Option<&PublicKey>,
    ) -> Result<String> {
        let me = self.clone();
        let payload = payload.to_string();
        let peer = peer.copied();
        let user = current_user.copied();
        tokio::task::spawn_blocking(move || {
            me.call_blocking(request, &payload, peer.as_ref(), user.as_ref())
        })
        .await
        .map_err(|e| anyhow!("signer task: {e}"))?
    }
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_stream_zap_glass_Glue_nativeInit<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    context: JObject<'caller>,
    files: JString<'caller>,
) {
    let outcome = env.with_env(|env| -> jni::errors::Result<()> {
        let files = files.try_to_string(env)?;
        let context = env.new_global_ref(&context)?;
        let vault = {
            let c = env.find_class(jni_str!("stream/zap/glass/KeyVault"))?;
            env.new_global_ref(c)?
        };
        let signer = {
            let c = env.find_class(jni_str!("stream/zap/glass/SignerBridge"))?;
            env.new_global_ref(c)?
        };
        let clipboard = {
            let c = env.find_class(jni_str!("stream/zap/glass/ClipboardBridge"))?;
            env.new_global_ref(c)?
        };
        let picker = {
            let c = env.find_class(jni_str!("stream/zap/glass/PickerBridge"))?;
            env.new_global_ref(c)?
        };
        let video = {
            let c = env.find_class(jni_str!("stream/zap/glass/VideoBridge"))?;
            env.new_global_ref(c)?
        };
        let _ = GLUE.set(Glue {
            context,
            vault,
            signer,
            clipboard,
            picker,
            video,
            files,
        });
        Ok(())
    });
    outcome.resolve::<jni::errors::ThrowRuntimeExAndDefault>();
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_stream_zap_glass_Glue_cli<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    args: JObjectArray<'caller, JString<'caller>>,
    stdin: JString<'caller>,
) -> JString<'caller> {
    let outcome = env.with_env(|env| -> jni::errors::Result<JString<'caller>> {
        let count = args.len(env)?;
        let mut argv = vec!["zap-glass".to_string()];
        for i in 0..count {
            let item = args.get_element(env, i)?;
            argv.push(item.try_to_string(env)?);
        }
        let input = stdin.try_to_string(env)?;
        let output = crate::run_captured(argv, &input);
        JString::from_str(env, output)
    });
    outcome.resolve::<jni::errors::ThrowRuntimeExAndDefault>()
}
