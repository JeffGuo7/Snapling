---
name: sample-orders
description: Prepare sample orders with 8 for blank shipping
---

# Prepare sample orders with 8 for blank shipping

Use on the sample orders or after the user agrees to fill blank shipping with 8. Multiply price by quantity and add shipping. Keep existing charges. Flag repeated order numbers. Preview changes in a draft. Save a copy only when asked.

```snapling-actions
{
  "steps": [
    {
      "op": "trim",
      "column": "Product"
    },
    {
      "op": "fill",
      "column": "Shipping",
      "value": "8"
    },
    {
      "op": "calculate",
      "column": "Total",
      "expression": "[Price]*[Qty]+[Shipping]"
    },
    {
      "op": "duplicates",
      "column": "Check",
      "source": "Order",
      "label": "Duplicate"
    }
  ]
}
```
