---
name: sample-orders
description: 按示例整理订单并补运费 8
---

# 按示例整理订单并补运费 8

只在用户选择示例订单或明确同意空白运费填 8 时使用。每行按单价乘数量再加运费，原有运费保留。订单号重复只做标记。所有改动先在草稿中预览，用户确认后另存副本。

```snapling-actions
{
  "steps": [
    {
      "op": "trim",
      "column": "商品"
    },
    {
      "op": "fill",
      "column": "运费",
      "value": "8"
    },
    {
      "op": "calculate",
      "column": "实付",
      "expression": "[单价]*[数量]+[运费]"
    },
    {
      "op": "duplicates",
      "column": "查重",
      "source": "订单号",
      "label": "重复"
    }
  ]
}
```
