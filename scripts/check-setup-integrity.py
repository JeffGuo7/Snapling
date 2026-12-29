"""Check a Windows EXE's mandatory label. Never execute or relabel the file."""
import ctypes as ct
from ctypes import wintypes as wt
from pathlib import Path
import sys


def file_level(path):
    adv = ct.WinDLL("advapi32", use_last_error=True)
    free = ct.WinDLL("kernel32").LocalFree
    free.argtypes = [wt.HLOCAL]
    free.restype = wt.HLOCAL
    ptr = ct.c_void_p
    get_info = adv.GetNamedSecurityInfoW
    get_info.argtypes = [wt.LPCWSTR, wt.DWORD, wt.DWORD, ptr, ptr, ptr,
                         ct.POINTER(ptr), ct.POINTER(ptr)]
    get_info.restype = wt.DWORD
    acl, descriptor = ptr(), ptr()
    # SE_FILE_OBJECT, LABEL_SECURITY_INFORMATION only. No audit privileges.
    error = get_info(str(path), 1, 0x10, None, None, None,
                     ct.byref(acl), ct.byref(descriptor))
    if error:
        raise ct.WinError(error)
    try:
        if acl.value:
            adv.GetAce.argtypes = [ptr, wt.DWORD, ct.POINTER(ptr)]
            adv.GetAce.restype = wt.BOOL
            # ACL.AceCount follows AclRevision, Sbz1, and AclSize.
            count = wt.WORD.from_address(acl.value + 4).value
            for index in range(count):
                ace = ptr()
                if not adv.GetAce(acl, index, ct.byref(ace)):
                    raise ct.WinError(ct.get_last_error())
                if ct.c_ubyte.from_address(ace.value).value != 0x11:
                    continue
                # SYSTEM_MANDATORY_LABEL_ACE: header, mask, S-1-16-<RID>.
                if (wt.WORD.from_address(ace.value + 2).value < 20 or
                        ct.string_at(ace.value + 8, 8) != b"\x01\x01\x00\x00\x00\x00\x00\x10"):
                    raise ValueError("Invalid mandatory label")
                return wt.DWORD.from_address(ace.value + 16).value
        return 0x2000  # An unlabeled file defaults to medium.
    finally:
        free(descriptor)


def main():
    if sys.platform != "win32" or len(sys.argv) != 2:
        sys.exit("Usage on Windows: python scripts/check-setup-integrity.py <exe>")
    path = Path(sys.argv[1]).resolve(strict=True)
    if not path.is_file():
        sys.exit("Expected an executable file")
    level = file_level(path)
    if level < 0x2000:
        print(f"SL-LOW-INTEGRITY: file S-1-16-{level}. Do not install from this location. "
              "Use About > Check for updates, or download from https://snapling.net/ "
              "into your personal Downloads folder.", file=sys.stderr)
        return 0x20000005
    print(f"Setup file level: S-1-16-{level}. Process restrictions are checked at startup.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
