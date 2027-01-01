//! Shows popups as Windows' own notifications, which stay in the notification centre.
//!
//! Each carries what is needed to find its message again, so nothing has to be remembered here. It
//! still works when this program was started again since, or is not running: Windows starts it then.

use std::{
    hash::{DefaultHasher, Hash, Hasher},
    path::Path,
};

use anyhow::{Context, Result};
use ntfly_core::api::APP_ID;
use tokio::sync::mpsc::unbounded_channel;
use windows::{
    Data::Xml::Dom::XmlDocument,
    UI::Notifications::{ToastNotification, ToastNotificationManager, ToastNotifier},
    Win32::{
        Foundation::{CLASS_E_NOAGGREGATION, E_POINTER},
        System::Com::{
            CLSCTX_LOCAL_SERVER, CoRegisterClassObject, IClassFactory, IClassFactory_Impl, REGCLS_MULTIPLEUSE,
        },
        UI::Notifications::{
            INotificationActivationCallback, INotificationActivationCallback_Impl, NOTIFICATION_USER_INPUT_DATA,
        },
    },
    core::{BOOL, GUID, HSTRING, IUnknown, Interface, PCWSTR, Ref, implement},
};

use crate::{
    bus::Bus,
    desktop,
    popup::{Abilities, Notice, Shown, Sign, Sound},
    registry, sounds, ui,
};

/// Names the object that Windows calls when a popup is pressed. Made up for this app.
const CALLED: GUID = GUID::from_u128(0x6f1d3c52_8a47_4b0e_9c65_2e7d1b94a3f8);
/// Windows shows no more buttons than this, and refuses popups that have more.
const MOST_BUTTONS: usize = 5;
/// Windows shows four lines, and refuses popups with very long texts.
const MOST_TEXT: usize = 1000;
const PICTURE: &[u8] = include_bytes!("../../../../data/windows/ntfly.png");

/// What the window's thread keeps. It is only loaded with the first popup.
#[derive(Default)]
pub struct Toasts(Option<ToastNotifier>);

impl Toasts {
    fn notifier(&mut self) -> windows::core::Result<&ToastNotifier> {
        if self.0.is_none() {
            self.0 = Some(ToastNotificationManager::CreateToastNotifierWithId(&APP_ID.into())?);
        }
        Ok(self.0.as_ref().expect("just made"))
    }
}

pub struct Notifier;

impl Notifier {
    pub async fn new(_: &Bus) -> Result<Self> {
        register().context("cannot introduce Ntfly to Windows")?;
        Ok(Self)
    }

    pub async fn abilities(&self) -> Result<Abilities> {
        Ok(Abilities { markup: false, buttons: true })
    }

    /// Shows a popup, in place of the one that the same message has already.
    pub async fn show(&self, shown: Shown, notice: &Notice<'_>) -> Result<()> {
        // A summary has no message, so the latest one of a topic replaces the others.
        let tag = tag(shown.sequence.as_deref());
        self.send(&content(Some(&shown), notice), tag, group(&shown.server, &shown.topic), notice).await
    }

    /// Shows a popup that nothing can be done with.
    pub async fn tell(&self, notice: &Notice<'_>) -> Result<()> {
        self.send(&content(None, notice), tag(None), "problem".into(), notice).await
    }

    async fn send(&self, xml: &str, tag: HSTRING, group: HSTRING, notice: &Notice<'_>) -> Result<()> {
        let xml = HSTRING::from(xml);
        ui::run(move |ui| {
            let document = XmlDocument::new()?;
            document.LoadXml(&xml)?;
            let toast = ToastNotification::CreateToastNotification(&document)?;
            toast.SetTag(&tag)?;
            toast.SetGroup(&group)?;
            ui.toasts.notifier()?.Show(&toast)
        })
        .await??;
        // Windows takes sounds of others only from apps of its store.
        if let Sound::File(file) = &notice.sound {
            let file = file.clone();
            tokio::task::spawn_local(async move { sounds::play(Some(&file)).await.ok() });
        }
        Ok(())
    }

    pub async fn close(&self, server: &str, topic: &str, sequence: Option<&str>) {
        let (tag, group) = (tag(sequence), group(server, topic));
        // It may be gone already, which is what we want.
        let _ =
            ui::run(move |_| ToastNotificationManager::History()?.RemoveGroupedTagWithId(&tag, &group, &APP_ID.into()))
                .await;
    }

    pub async fn close_topic(&self, server: &str, topic: &str) {
        let group = group(server, topic);
        let _ = ui::run(move |_| ToastNotificationManager::History()?.RemoveGroupWithId(&group, &APP_ID.into())).await;
    }

    /// Calls `clicked` with the key of every button that is pressed.
    pub async fn listen(&self, clicked: impl Fn(Shown, String)) -> Result<()> {
        let (sender, mut clicks) = unbounded_channel();
        *ui::CLICKS.lock().unwrap() = Some(sender);
        // Only now, because a click that started this program is delivered right after.
        // SAFETY: the object is one of ours. Windows keeps it for as long as the program runs.
        ui::run(|_| unsafe {
            CoRegisterClassObject(&CALLED, &IClassFactory::from(Factory), CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE)
        })
        .await??;
        while let Some(click) = clicks.recv().await {
            if let Some((shown, key)) = read(&click) {
                clicked(shown, key);
            }
        }
        Ok(())
    }
}

/// Tells Windows the app's name and icon, and what to start when a popup is pressed.
fn register() -> Result<()> {
    let picture = desktop::data_dir()?.join("ntfly.png");
    if !std::fs::metadata(&picture).is_ok_and(|file| file.len() == PICTURE.len() as u64) {
        std::fs::write(&picture, PICTURE)?;
    }
    let app = format!(r"Software\Classes\AppUserModelId\{APP_ID}");
    let class = format!("{{{CALLED:?}}}");
    registry::set(&app, "DisplayName", "Ntfly")?;
    registry::set(&app, "IconUri", &picture.to_string_lossy())?;
    registry::set(&app, "CustomActivator", &class)?;
    let program = std::env::current_exe()?;
    registry::set(&format!(r"Software\Classes\CLSID\{class}\LocalServer32"), "", &format!("\"{}\"", program.display()))
}

fn number(of: impl Hash) -> HSTRING {
    let mut hasher = DefaultHasher::new();
    of.hash(&mut hasher);
    format!("{:016x}", hasher.finish()).into()
}

/// Names a popup within its group. Windows allows no more than 64 characters.
fn tag(sequence: Option<&str>) -> HSTRING {
    number(sequence)
}

fn group(server: &str, topic: &str) -> HSTRING {
    number((server, topic))
}

/// What a popup carries, and gives back when it is pressed.
fn write(shown: &Shown, key: &str) -> String {
    serde_json::json!([shown.server, shown.topic, shown.sequence, key]).to_string()
}

fn read(click: &str) -> Option<(Shown, String)> {
    let (server, topic, sequence, key) = serde_json::from_str(click).ok()?;
    Some((Shown { server, topic, sequence, token: None }, key))
}

/// The popup in the language that Windows wants it in.
fn content(shown: Option<&Shown>, notice: &Notice<'_>) -> String {
    let carry = |key: &str| shown.map(|shown| escape(&write(shown, key))).unwrap_or_default();
    // One that stays until it is pressed must have a button. Urgent ones ask to be let through
    // while the user must not be disturbed. Older versions of Windows ignore that.
    let kind = match notice {
        Notice { lasting: true, .. } => " scenario=\"reminder\"",
        Notice { urgency: 2, .. } => " scenario=\"urgent\"",
        _ => "",
    };
    let mut xml = format!("<toast launch=\"{}\"{kind}><visual><binding template=\"ToastGeneric\">", carry("default"));
    let title = match notice.sign {
        Sign::Message => notice.title.to_owned(),
        Sign::Warning | Sign::Problem => format!("⚠️ {}", notice.title),
    };
    for text in [&title, notice.body].into_iter().filter(|text| !text.is_empty()) {
        xml.push_str(&format!("<text>{}</text>", escape(shorten(text))));
    }
    if notice.label != notice.title && notice.sign == Sign::Message {
        xml.push_str(&format!("<text placement=\"attribution\">{}</text>", escape(notice.label)));
    }
    for (image, place) in [(notice.image, " placement=\"appLogoOverride\""), (notice.picture, "")] {
        if let Some(image) = image.and_then(Path::to_str) {
            let address = image.replace('\\', "/").replace('%', "%25").replace('#', "%23");
            xml.push_str(&format!("<image{place} src=\"file:///{}\"/>", escape(&address)));
        }
    }
    xml.push_str("</binding></visual>");
    // A click on the popup itself needs no button, unless it would have none but has to.
    let mut buttons: Vec<_> = notice.buttons.iter().filter(|(key, _)| *key != "default" || notice.lasting).collect();
    // The app's own come last and are always the same, so those of the message make room for them.
    let own = buttons.iter().filter(|(key, _)| key.parse::<usize>().is_err()).count();
    let room = MOST_BUTTONS.saturating_sub(own);
    buttons.retain(|(key, _)| key.parse::<usize>().map_or(true, |i| i < room));
    if !buttons.is_empty() {
        xml.push_str("<actions>");
        for (key, text) in buttons {
            xml.push_str(&format!("<action content=\"{}\" arguments=\"{}\"/>", escape(text), carry(key)));
        }
        xml.push_str("</actions>");
    }
    xml.push_str(match notice.sound {
        Sound::Desktop => "<audio src=\"ms-winsoundevent:Notification.Default\"/></toast>",
        // Without this, Windows plays its own.
        _ => "<audio silent=\"true\"/></toast>",
    });
    xml
}

fn shorten(text: &str) -> &str {
    text.char_indices().nth(MOST_TEXT).map_or(text, |(at, _)| &text[..at])
}

/// Text for XML. Characters that XML cannot hold in any form are left out.
fn escape(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => safe.push_str("&amp;"),
            '<' => safe.push_str("&lt;"),
            '>' => safe.push_str("&gt;"),
            '"' => safe.push_str("&quot;"),
            '\n' | '\t' => safe.push(c),
            '\u{fffe}' | '\u{ffff}' => {}
            c if c < ' ' => {}
            c => safe.push(c),
        }
    }
    safe
}

/// Makes a [`Callback`] whenever Windows wants one.
#[implement(IClassFactory)]
struct Factory;

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<IUnknown>,
        kind: *const GUID,
        object: *mut *mut core::ffi::c_void,
    ) -> windows::core::Result<()> {
        if object.is_null() || kind.is_null() {
            return Err(E_POINTER.into());
        }
        // SAFETY: Windows gives valid pointers, and they are not null.
        unsafe {
            *object = std::ptr::null_mut();
            if !outer.is_null() {
                return Err(CLASS_E_NOAGGREGATION.into());
            }
            INotificationActivationCallback::from(Callback).query(kind, object).ok()
        }
    }

    fn LockServer(&self, _: BOOL) -> windows::core::Result<()> {
        Ok(())
    }
}

/// Hears of pressed popups.
#[implement(INotificationActivationCallback)]
struct Callback;

impl INotificationActivationCallback_Impl for Callback_Impl {
    fn Activate(
        &self,
        _app: &PCWSTR,
        carried: &PCWSTR,
        _data: *const NOTIFICATION_USER_INPUT_DATA,
        _count: u32,
    ) -> windows::core::Result<()> {
        // SAFETY: Windows gives a text that ends with a 0, or nothing.
        let carried = if carried.is_null() { String::new() } else { unsafe { carried.to_string() }? };
        if let Some(clicks) = &*ui::CLICKS.lock().unwrap() {
            let _ = clicks.send(carried);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_popups() {
        let shown = Shown {
            server: "https://ntfy.example".into(),
            topic: "home".into(),
            sequence: Some("a\"b".into()),
            token: None,
        };
        let buttons = [
            ("default", "Open"),
            ("0", "A&B"),
            ("1", "b"),
            ("2", "c"),
            ("3", "d"),
            ("copy", "Copy"),
            ("snooze", "Snooze"),
        ];
        let notice = Notice {
            label: "Home",
            title: "<Disk>\u{1b}",
            body: "full\n\"now\"",
            sign: Sign::Message,
            image: Some(Path::new(r"C:\my icons\50%.png")),
            picture: Some(Path::new(r"C:\files\a & b.jpg")),
            buttons: &buttons,
            urgency: 2,
            lasting: false,
            sound: Sound::Silent,
        };
        let xml = content(Some(&shown), &notice);
        assert!(xml.contains("<text>&lt;Disk&gt;</text><text>full\n&quot;now&quot;</text>"), "{xml}");
        assert!(xml.contains("file:///C:/my icons/50%25.png") && xml.contains("scenario=\"urgent\""));
        assert!(xml.contains("<image src=\"file:///C:/files/a &amp; b.jpg\"/>"), "{xml}");
        assert_eq!(xml.matches("<action ").count(), MOST_BUTTONS);
        assert!(xml.contains("Snooze") && xml.contains("A&amp;B") && !xml.contains("\"Open\""));
        let document = XmlDocument::new();
        if let Ok(document) = document {
            document.LoadXml(&HSTRING::from(&xml)).unwrap();
        }
        assert_eq!(read(&write(&shown, "copy")), Some((shown, "copy".into())));
        assert_eq!(read("something else"), None);
    }

    /// Shows real popups. Needs Windows itself, with a user who is signed in:
    /// cargo test -p ntflyd -- --ignored reaches_windows
    #[tokio::test]
    #[ignore = "needs a Windows desktop"]
    async fn reaches_windows() {
        use windows::{
            Win32::{
                Foundation::{LPARAM, WPARAM},
                System::Com::CoCreateInstance,
                UI::WindowsAndMessaging::{FindWindowW, SendMessageW, WM_APP},
            },
            core::w,
        };

        let count = || async {
            let history =
                |_: &mut ui::Ui| ToastNotificationManager::History()?.GetHistoryWithId(&APP_ID.into())?.Size();
            // Windows takes a moment to write popups down.
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            ui::run(history).await.unwrap().unwrap()
        };
        ui::start().await.unwrap();
        // Any program can send this, with anything in it.
        unsafe {
            let window = FindWindowW(w!("NtflyService"), None).unwrap();
            SendMessageW(window, WM_APP, Some(WPARAM(1)), Some(LPARAM(0x1234)));
        }
        assert_eq!(ui::run(|_| 5).await.unwrap(), 5);
        register().unwrap();
        let popup = |sequence: &str| Shown {
            server: "https://ntfy.example".into(),
            topic: "test".into(),
            sequence: Some(sequence.into()),
            token: None,
        };
        let notice = |title| Notice {
            label: "Test",
            title,
            body: "Text",
            sign: Sign::Message,
            image: None,
            picture: None,
            buttons: &[("default", "Open"), ("snooze", "Snooze")],
            urgency: 1,
            lasting: false,
            sound: Sound::Silent,
        };
        let before = count().await;
        Notifier.show(popup("a"), &notice("First")).await.unwrap();
        Notifier.show(popup("b"), &notice("Second")).await.unwrap();
        Notifier.show(popup("a"), &notice("First again")).await.unwrap();
        assert_eq!(count().await, before + 2, "a popup replaces the one of the same message");
        Notifier.close("https://ntfy.example", "test", Some("a")).await;
        assert_eq!(count().await, before + 1);
        Notifier.close_topic("https://ntfy.example", "test").await;
        assert_eq!(count().await, before);

        // Presses a button the way Windows does, from another process or thread.
        let (heard, mut presses) = unbounded_channel();
        let listen = Notifier.listen(|shown, key| drop(heard.send((shown, key))));
        let press = async {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            let carried = HSTRING::from(write(&popup("a"), "snooze"));
            let pressed = tokio::task::spawn_blocking(move || {
                use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
                // SAFETY: the texts live until the call returns.
                unsafe {
                    CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
                    let callback: INotificationActivationCallback =
                        CoCreateInstance(&CALLED, None, CLSCTX_LOCAL_SERVER)?;
                    callback.Activate(&HSTRING::from(APP_ID), &carried, &[])
                }
            });
            pressed.await.unwrap().unwrap();
            presses.recv().await.unwrap()
        };
        let pressed = tokio::select! {
            result = listen => panic!("stopped listening: {result:?}"),
            pressed = press => pressed,
        };
        assert_eq!(pressed, (popup("a"), "snooze".into()));
    }
}
