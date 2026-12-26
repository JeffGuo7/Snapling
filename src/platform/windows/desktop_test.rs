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
