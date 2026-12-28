//! Test target only. Run via scripts/windows-smoke.py on a private desktop.
#[link(name = "user32")]
unsafe extern "system" {
    fn SetThreadDesktop(desktop: isize) -> i32;
    fn GetUserObjectInformationW(
        h: isize,
        index: i32,
        out: *mut u16,
        cap: u32,
        needed: *mut u32,
    ) -> i32;
}

#[test]
#[ignore = "requires an isolated desktop and a scratch copy of the test executable"]
fn isolated() {
    attach();
    if std::env::var("SNAPLING_QA_STORE").as_deref() == Ok("1") {
        let local = std::env::current_dir().unwrap().join("LocalState");
        super::store::simulate(local.clone());
        assert_eq!(super::provider::config(), local.join("provider.json"));
        assert!(!super::update::installed());
        let mut client = super::update::Client::default();
        client.click();
        assert!(!client.busy());
        assert!(matches!(client.state, super::update::State::Idle));
        super::provider::check_consent();
    }
    super::main();
    // Only the dedicated single-test process is allowed here. Its test
    // worker cannot detach back to the interactive desktop after running
    // a private UI. All app windows and hooks have already been dropped.
    std::fs::write("ui-closed", b"ok").unwrap();
}

pub(super) fn attach() {
    let name = std::env::var("SNAPLING_QA_DESKTOP").unwrap();
    let h = std::env::var("SNAPLING_QA_HANDLE")
        .unwrap()
        .parse::<isize>()
        .unwrap();
    let id = super::wide(&name);
    assert!(name.starts_with("snapling_qa_") && id.len() < 128 && h != 0);
    let mut buf = [0u16; 128];
    assert_ne!(
        unsafe { GetUserObjectInformationW(h, 2, buf.as_mut_ptr(), 256, std::ptr::null_mut()) },
        0
    );
    assert_eq!(&buf[..id.len()], &id);
    let path = std::env::current_exe().unwrap();
    assert_eq!(path.parent().unwrap().file_name().unwrap(), name.as_str());
    assert_ne!(unsafe { SetThreadDesktop(h) }, 0);
    // The interactive IME broker cannot service a private test desktop.
    unsafe {
        windows_sys::Win32::UI::Input::Ime::ImmDisableIME(0);
    }
}

pub(super) const LANGUAGE: u32 = super::WM_APP + 191;

pub(super) const DROP_PLUGINS: u32 = super::WM_APP + 192;

/// Explorer transfers ownership of a double-terminated UTF-16 file list.
/// Build the same handle inside the isolated process without using the clipboard.
pub(super) unsafe fn drop_plugins(bar: super::HWND) {
    use super::*;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::Memory::*;
    let mut paths = std::fs::read_dir(std::env::current_dir().unwrap().join("drop"))
        .unwrap()
        .map(|item| item.unwrap().path())
        .collect::<Vec<_>>();
    paths.sort();
    let mut names = Vec::new();
    for file in paths {
        names.extend(file.as_os_str().encode_wide());
        names.push(0);
    }
    names.push(0);
    let offset = size_of::<DROPFILES>();
    let block = GlobalAlloc(GMEM_MOVEABLE, offset + names.len() * 2);
    assert!(!block.is_null());
    let buffer = GlobalLock(block).cast::<u8>();
    assert!(!buffer.is_null());
    buffer.cast::<DROPFILES>().write(DROPFILES {
        pFiles: offset as u32,
        fWide: 1,
        ..Default::default()
    });
    buffer
        .add(offset)
        .cast::<u16>()
        .copy_from_nonoverlapping(names.as_ptr(), names.len());
    GlobalUnlock(block);
    if PostMessageW(bar, WM_DROPFILES, block as usize, 0) == 0 {
        GlobalFree(block);
        panic!("could not post the file drop")
    }
}

pub(super) fn reading_sample() {
    use super::*;
    use locale::Language::*;
    let mut card = Card::new(POINT { x: 200, y: 200 });
    let en = "Select text and click the middle mouse button to translate it.";
    let zh = "选中文字，按一下鼠标中键即可翻译。";
    let (src, dst) = match locale::ui() {
        Zh => (en, zh),
        En => (zh, en),
        Ja => (
            en,
            "テキストを選択し、マウスの中ボタンをクリックすると翻訳できます。",
        ),
        Ko => (
            en,
            "텍스트를 선택하고 마우스 가운데 버튼을 누르면 번역할 수 있습니다.",
        ),
    };
    card.scale = 144;
    card.source = src.into();
    card.title = engine::label(src);
    card.valid = true;
    card.body = dst.into();
    let (image, _) = card.render().unwrap();
    assert_eq!(card.max_scroll, 0);
    save_png(
        "reading.png".as_ref(),
        image.w,
        image.h,
        image.pixels(rect(0, 0, image.w, image.h)).unwrap(),
    )
    .unwrap();
    card.body = format!("{dst}\n\n").repeat(60);
    card.render().unwrap();
    assert!(card.max_scroll > 0);
    let previous = card.max_scroll / 2;
    card.scroll = previous;
    card.flip();
    card.render().unwrap();
    assert_eq!(card.scroll, 0);
    card.flip();
    card.render().unwrap();
    assert_eq!(card.scroll, previous);
}
