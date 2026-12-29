---
name: sample-orders
description: 주문 예시의 빈 배송비를 8로 채우기
---

# 주문 예시의 빈 배송비를 8로 채우기

주문 예시 또는 사용자가 빈 배송비에 8을 넣기로 동의한 표에만 사용합니다. 기존 배송비는 유지하고 단가와 수량을 곱한 후 배송비를 더합니다. 중복 주문번호를 표시합니다. 초안을 확인한 다음 사용자 요청에 따라 사본을 저장합니다.

```snapling-actions
{
  "steps": [
    {
      "op": "trim",
      "column": "상품"
    },
    {
      "op": "fill",
      "column": "배송비",
      "value": "8"
    },
    {
      "op": "calculate",
      "column": "결제액",
      "expression": "[단가]*[수량]+[배송비]"
    },
    {
      "op": "duplicates",
      "column": "확인",
      "source": "주문번호",
      "label": "중복"
    }
  ]
}
```
