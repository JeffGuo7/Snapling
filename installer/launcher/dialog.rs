use std::io;
use std::ptr::null_mut;
use windows_sys::Win32::{
    Globalization::GetUserDefaultUILanguage,
    UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW},
};

#[derive(Debug)]
pub enum Problem {
    Restricted,
    Update,
    Profile(io::Error),
    Path,
    Package,
    Space(u64),
    Start(io::Error),
    Launch(io::Error),
}

fn locale(id: u16) -> usize {
    match id & 0x3ff {
        0x04 => 0, // Chinese
        0x11 => 2, // Japanese
        0x12 => 3, // Korean
        _ => 1,
    }
}

impl Problem {
    pub fn code(&self) -> i32 {
        match self {
            // Bit 29 marks an application-defined code. Keep Win32 ERROR_ACCESS_DENIED
            // (5) distinct from a preflight rejection before any installation I/O.
            Self::Restricted => 0x2000_0005,
            Self::Update => 5,
            Self::Space(_) => 112,
            Self::Path => 206,
            Self::Package => 13,
            Self::Profile(e) | Self::Start(e) | Self::Launch(e) => e.raw_os_error().unwrap_or(2),
        }
    }

    fn message(&self, lang: usize) -> String {
        let message = match self {
            Self::Update => [
                "更新未完成。请关闭轻划后重试，或前往 snapling.net 下载最新安装包。",
                "Update failed. Close Snapling and try again, or download the latest installer from snapling.net.",
                "更新できませんでした。Snapling を終了して再試行するか、snapling.net から最新版をダウンロードしてください。",
                "업데이트하지 못했습니다. Snapling을 종료하고 다시 시도하거나 snapling.net에서 최신 버전을 다운로드하세요.",
            ],
            Self::Restricted => [
                "Windows 正在以低完整性运行安装器，安装尚未开始。\n\n已有轻划？请在「关于轻划」中检查更新。首次安装请从 https://snapling.net/ 重新下载到个人「下载」文件夹，再从文件资源管理器打开。若仍受限，请联系设备管理员。",
                "Windows started Setup at low integrity. Installation has not begun.\n\nAlready using Snapling? Check for updates in About Snapling. For a new install, download a fresh copy from https://snapling.net/ to your Downloads folder and open it in File Explorer. If the restriction persists, contact your administrator.",
                "Windows がインストーラーを低い整合性レベルで起動したため、インストールは開始されていません。\n\nお使いの方は「Snapling について」で更新を確認してください。初回は https://snapling.net/ から個人の「ダウンロード」に再度ダウンロードし、エクスプローラーで開いてください。制限が続く場合は管理者にご相談ください。",
                "Windows에서 설치 프로그램을 낮은 무결성 수준으로 실행하여 설치를 시작하지 않았습니다.\n\n이미 설치했다면 ‘Snapling 정보’에서 업데이트를 확인하세요. 처음 설치한다면 https://snapling.net/ 에서 개인 다운로드 폴더로 다시 받아 파일 탐색기에서 여세요. 제한이 계속되면 관리자에게 문의하세요.",
            ],
            Self::Profile(_) => [
                "无法在当前用户的本地应用数据目录中准备安装文件。请检查该目录是否可写，以及磁盘是否有可用空间。",
                "Setup could not prepare files in your local application data folder. Check write access and free disk space.",
                "ローカルのアプリデータフォルダーにファイルを準備できません。書き込み権限とディスクの空き容量を確認してください。",
                "사용자의 로컬 앱 데이터 폴더에 설치 파일을 준비할 수 없습니다. 쓰기 권한과 디스크 여유 공간을 확인하세요.",
            ],
            Self::Path => [
                "当前用户的本地应用数据路径过长，无法安全安装。请联系设备管理员。",
                "Your local application data path is too long for this installer. Contact your administrator.",
                "ローカルのアプリデータのパスが長すぎます。管理者にご相談ください。",
                "로컬 앱 데이터 폴더 경로가 너무 깁니다. 관리자에게 문의하세요.",
            ],
            Self::Package => [
                "安装包校验失败。请从 snapling.net 重新下载完整的 EXE 文件。",
                "The installer failed verification. Download the complete EXE again from snapling.net.",
                "インストーラーの検証に失敗しました。snapling.net から EXE を再度ダウンロードしてください。",
                "설치 파일 검증에 실패했습니다. snapling.net에서 EXE 파일을 다시 받으세요.",
            ],
            Self::Space(mib) => return [
                format!("用户目录所在的磁盘空间不足。请确保至少有 {mib} MiB 可用空间，再运行安装程序。"),
                format!("Setup needs at least {mib} MiB free on your user profile drive. Free up space and try again."),
                format!("ユーザーフォルダーのドライブに {mib} MiB 以上の空き容量を確保してから再度お試しください。"),
                format!("사용자 폴더가 있는 드라이브에 {mib} MiB 이상의 여유 공간을 확보한 후 다시 시도하세요."),
            ][lang].clone(),
            Self::Start(_) => [
                "无法启动安装向导。请检查 Windows 给出的错误。若设备有应用安装限制，请联系管理员。",
                "The setup wizard could not start. Check the Windows error. Contact your administrator if app installation is restricted.",
                "インストールウィザードを開始できません。Windows のエラーを確認し、制限がある場合は管理者にご相談ください。",
                "설치 마법사를 시작할 수 없습니다. Windows 오류를 확인하고 앱 설치가 제한되었다면 관리자에게 문의하세요.",
            ],
            Self::Launch(_) => [
                "轻划已安装。自动启动失败，请从开始菜单打开轻划。",
                "Snapling is installed. Open it from the Start menu because automatic launch failed.",
                "インストールは完了しました。自動で起動できないためスタートメニューから開いてください。",
                "설치는 완료됐지만 자동으로 실행되지 않았습니다. 시작 메뉴에서 Snapling을 여세요.",
            ],
        };
        match self {
            Self::Profile(e) | Self::Start(e) | Self::Launch(e) => {
                format!("{}\n\n{e}", message[lang])
            }
            Self::Restricted => format!(
                "{}\n\n[SL-LOW-INTEGRITY · {:#010X}]",
                message[lang],
                self.code()
            ),
            _ => message[lang].into(),
        }
    }
}

pub fn show(problem: &Problem) {
    let lang = locale(unsafe { GetUserDefaultUILanguage() });
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let title = wide(
        [
            "安装轻划",
            "Snapling Setup",
            "Snapling のインストール",
            "Snapling 설치",
        ][lang],
    );
    let text = wide(&problem.message(lang));
    unsafe {
        MessageBoxW(
            null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        )
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restricted_setup_has_a_stable_code_distinct_from_write_failures() {
        let issue = Problem::Restricted;
        assert_eq!(issue.code(), 0x2000_0005);
        assert_eq!(Problem::Profile(io::Error::from_raw_os_error(5)).code(), 5);
        assert_eq!(Problem::Update.code(), 5);
        for lang in 0..4 {
            let text = issue.message(lang);
            assert!(text.contains("SL-LOW-INTEGRITY") && text.contains("0x20000005"));
            assert!(text.contains("https://snapling.net/"));
        }
    }

    #[test]
    fn all_error_states_have_four_localized_messages() {
        let ids = [0x0804, 0x0409, 0x0411, 0x0412];
        let error = || io::Error::from_raw_os_error(5);
        for issue in [
            Problem::Restricted,
            Problem::Update,
            Problem::Space(126),
            Problem::Path,
            Problem::Package,
            Problem::Profile(error()),
            Problem::Launch(error()),
            Problem::Start(error()),
        ] {
            assert_ne!(issue.code(), 0);
            let messages = ids.map(|id| issue.message(locale(id)));
            let unique = messages.iter().collect::<std::collections::HashSet<_>>();
            assert_eq!(unique.len(), 4);
            assert!(messages.iter().all(|s| !s.trim().is_empty()));
        }
        assert_eq!(locale(0x040c), 1);
        assert_eq!(locale(0x0404), 0);
    }
}
