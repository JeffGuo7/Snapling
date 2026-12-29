---
name: sample-orders
description: 注文サンプルの空欄送料を8で補う
---

# 注文サンプルの空欄送料を8で補う

注文サンプルまたは送料の空欄を8とすることをユーザーが承認した表だけで使います。既存の送料を残し、単価×数量に送料を加算します。重複した注文番号に印を付けます。下書きを確認し、依頼があればコピーを保存します。

```snapling-actions
{
  "steps": [
    {
      "op": "trim",
      "column": "商品"
    },
    {
      "op": "fill",
      "column": "送料",
      "value": "8"
    },
    {
      "op": "calculate",
      "column": "支払額",
      "expression": "[単価]*[数量]+[送料]"
    },
    {
      "op": "duplicates",
      "column": "確認",
      "source": "注文番号",
      "label": "重複"
    }
  ]
}
```
