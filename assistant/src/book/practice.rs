//! Two small synthetic sheets. They use the same matcher and export code
//! as user documents, with one ambiguous ID, one missing ID and a blank.
use super::{Book, Result};
use std::fmt::Write;

struct Example {
    target: &'static str,
    source: &'static str,
    fields: [&'static str; 5],
    names: [&'static str; 10],
    prompt: &'static str,
}
const DATA: [Example; 4] = [
    Example {
        target: "发货清单",
        source: "商品资料",
        fields: ["货号", "商品名", "单价", "数量", "订单号"],
        names: [
            "手写限定名称",
            "海盐香薰",
            "木托盘",
            "月白餐碟",
            "风铃茶杯",
            "墨绿杯垫",
            "竹编杯垫",
            "小叶茶匙",
            "玻璃冷水壶",
            "收纳盒",
        ],
        prompt: "按货号从商品资料补全商品名和单价",
    },
    Example {
        target: "Dispatch",
        source: "Catalog",
        fields: ["SKU", "Product", "Price", "Qty", "Order"],
        names: [
            "Custom title",
            "Sea salt candle",
            "Wooden tray",
            "White dish",
            "Glass cup",
            "Green coaster",
            "Bamboo mat",
            "Tea spoon",
            "Glass jug",
            "Box",
        ],
        prompt: "Fill Product and Price from Catalog by SKU",
    },
    Example {
        target: "出荷一覧",
        source: "商品台帳",
        fields: ["品番", "商品名", "単価", "数量", "注文番号"],
        names: [
            "手入力の名称",
            "キャンドル",
            "木のトレイ",
            "白い小皿",
            "湯のみ",
            "緑のコースター",
            "竹のコースター",
            "茶さじ",
            "ガラスの水差し",
            "収納箱",
        ],
        prompt: "商品台帳から品番で商品名と単価を補完",
    },
    Example {
        target: "배송목록",
        source: "상품정보",
        fields: ["품번", "상품명", "단가", "수량", "주문번호"],
        names: [
            "직접 입력한 이름",
            "소금 향초",
            "나무 쟁반",
            "흰 접시",
            "유리잔",
            "녹색 받침",
            "대나무 받침",
            "찻숟가락",
            "유리 물병",
            "수납함",
        ],
        prompt: "상품정보에서 품번 기준으로 상품명 및 단가 채우기",
    },
];

impl Book {
    pub fn lookup_example(lang: usize) -> Result<(Self, &'static str)> {
        let ex = DATA.get(lang).ok_or("invalid")?;
        let mut a = ex.fields.join("\t");
        let mut b = ex.fields[..3].join("\t");
        for (index, (id, name, price, qty)) in [
            ("001", "", "", 4),
            ("A-02", ex.names[0], "", 1),
            ("A-03", "", "32", 2),
            ("A-04", "", "", 2),
            ("A-05", "", "", 1),
            ("A-06", "", "", 3),
            ("A-07", ex.names[1], "68", 2),
            ("A-08", "", "", 1),
        ]
        .into_iter()
        .enumerate()
        {
            let _ = write!(a, "\n{id}\t{name}\t{price}\t{qty}\tDS-{}", 201 + index);
        }
        for (id, name, price) in [
            ("A-02", 2, "128"),
            ("A-03", 3, "39"),
            ("001", 4, "39.9"),
            ("A-04", 5, "12.5"),
            ("A-04", 6, "11.25"),
            ("A-06", 7, "9.8"),
            ("A-07", 1, "68"),
            ("A-08", 8, ""),
            ("1", 9, "99"),
        ] {
            let _ = write!(b, "\n{id}\t{}\t{price}", ex.names[name]);
        }
        let mut target = Book::text(&a)?;
        let mut reference = Book::text(&b)?;
        target.grid_mut().name = ex.target.into();
        target.name = ex.target.into();
        reference.grid_mut().name = ex.source.into();
        target.sheets.extend(reference.sheets);
        Ok((target, ex.prompt))
    }
}
