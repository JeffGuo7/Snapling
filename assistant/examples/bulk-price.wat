(module
  ;; Both inputs and the returned price are fixed-point integers, scale 10,000.
  ;; Three or more units receive 10% off. Avoid a price * 9 intermediate.
  (func (export "calculate") (param i64 i64) (result i64)
    local.get 1
    i64.const 30000
    i64.ge_s
    if (result i64)
      local.get 0
      local.get 0
      i64.const 10
      i64.div_s
      i64.sub
    else
      local.get 0
    end))
