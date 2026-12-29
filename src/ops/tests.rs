use super::*;
#[test]
fn local_jobs() {
    let dir = std::env::temp_dir().join(format!("snapling-job-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let a = dir.join("甲.txt");
    let b = dir.join("乙.txt");
    let paths = vec![a.clone(), b.clone()];
    save(&a, b"1").unwrap();
    save(&b, b"2").unwrap();
    for bad in ["CON", "../test", "x:y", "t?", "a.", "NUL.txt", "..", "Com1"] {
        assert!(target(&a, bad, 1).is_err())
    }
    assert!(execute(&plan(&paths, "same").unwrap()).is_err());
    let changes = plan(&paths, "{n}-{name}").unwrap();
    let other = dir.join("002-乙.txt");
    save(&other, b"occupied").unwrap();
    assert!(execute(&changes).is_err());
    assert!(a.exists());
    fs::remove_file(&other).unwrap();
    let inverse = execute(&changes).unwrap();
    assert_eq!(fs::read(&other).unwrap(), b"2");
    save(&a, b"new").unwrap();
    assert!(execute(&inverse).is_err());
    fs::remove_file(&a).unwrap();
    execute(&inverse).unwrap();
    assert!(a.exists() && b.exists());
    fs::write(&b, b"edited").unwrap();
    assert!(execute(&changes).is_err());
    let p = dir.join("测试.png");
    let code = qr("你好 • Snapling").unwrap();
    save(&p, &png(&code).unwrap()).unwrap();
    assert_eq!(decode_qr(&p).unwrap(), "你好 • Snapling");
    assert!(decode_qr(&a).is_err());
    assert!(thumbnail(&p).unwrap().height() <= 800);
    let jpg = image_file(&p, 200, true).unwrap();
    assert_eq!(decode_qr(&jpg).unwrap(), "你好 • Snapling");
    assert_eq!(image::image_dimensions(&jpg).unwrap(), (200, 200));
    assert!(image_file(&p, 200, true).is_err());
    assert!(qr(" ").is_err());
    assert!(qr(&"中".repeat(3000)).is_err());
    let (s, i, d) = diff("同\r\n旧", "同\n新").unwrap();
    assert_eq!((i, d), (1, 1));
    assert!(s.contains("− 0002") && s.contains("+ 0002"));
    fs::remove_dir_all(&dir).unwrap();
}
