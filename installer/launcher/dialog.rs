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
            Self::Restricted | Self::Update => 5,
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
                "Windows 限制了此安装程序的写入权限，安装尚未开始。请从 snapling.net 下载官方安装包，保存到个人「下载」文件夹后打开。受管理的设备请联系管理员。",
                "Windows has restricted this installer. Setup has not started. Download Snapling from snapling.net to your personal Downloads folder and open it there. On a managed device, contact your administrator.",
                "Windows により書き込みが制限されています。インストールは開始されていません。snapling.net から個人の「ダウンロード」フォルダーに保存して開いてください。管理対象の端末では管理者にご相談ください。",
                "Windows에서 쓰기를 제한해 설치를 시작하지 않았습니다. snapling.net에서 설치 파일을 개인 다운로드 폴더에 받아 여세요. 관리되는 기기는 관리자에게 문의하세요.",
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
