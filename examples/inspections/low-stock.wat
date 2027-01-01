(module
  ;; Return 1 when available stock is below the reorder point.
  (func (export "calculate") (param i64 i64) (result i64)
    local.get 0
    local.get 1
    i64.lt_s
    i64.extend_i32_u))
