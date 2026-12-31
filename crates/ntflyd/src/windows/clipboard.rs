//! Copies text.

use anyhow::{Context, Result};
use windows::Win32::{
    Foundation::{GlobalFree, HANDLE},
    System::{
        DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
        Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
        Ole::CF_UNICODETEXT,
    },
};

use crate::{bus::Bus, ui};

pub async fn copy(_: &Bus, text: &str) -> Result<()> {
    let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
    // Another program may hold the clipboard for a moment.
    for _ in 0..10 {
        let text = text.clone();
        if ui::run(move |ui| put(ui, &text)).await?? {
            return Ok(());
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    anyhow::bail!("another program keeps the clipboard busy")
}

/// Returns false if the clipboard is in use.
fn put(ui: &ui::Ui, text: &[u16]) -> Result<bool> {
    // SAFETY: the memory is as large as the text. It belongs to Windows once the clipboard has it.
    unsafe {
        if OpenClipboard(Some(ui.window)).is_err() {
            return Ok(false);
        }
        let result = (|| {
            EmptyClipboard()?;
            let memory = GlobalAlloc(GMEM_MOVEABLE, size_of_val(text))?;
            let place = GlobalLock(memory).cast::<u16>();
            if !place.is_null() {
                place.copy_from_nonoverlapping(text.as_ptr(), text.len());
                let _ = GlobalUnlock(memory);
            }
            SetClipboardData(CF_UNICODETEXT.0.into(), Some(HANDLE(memory.0)))
                .inspect_err(|_| drop(GlobalFree(Some(memory))))
        })();
        let _ = CloseClipboard();
        result.context("cannot copy")?;
        Ok(true)
    }
}
