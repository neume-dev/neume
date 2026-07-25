(component
  (core module $module
    (memory (export "memory") 2)
    (global $heap (mut i32) (i32.const 65536))
    (func $alloc (param $align i32) (param $size i32) (result i32)
      (local $result i32)
      global.get $heap
      local.get $align i32.const 1 i32.sub i32.add
      i32.const 0 local.get $align i32.sub i32.and
      local.tee $result
      local.get $size
      i32.add
      global.set $heap
      local.get $result)
    (func (export "cabi_realloc") (param i32 i32 i32 i32) (result i32)
      local.get 2 local.get 3
      call $alloc)
    (func $ok (param $ptr i32) (param $len i32) (result i32)
      (local $ret i32)
      i32.const 4 i32.const 12
      call $alloc
      local.tee $ret
      i32.const 0
      i32.store
      local.get $ret i32.const 4 i32.add local.get $ptr i32.store
      local.get $ret i32.const 8 i32.add local.get $len i32.store
      local.get $ret)
    (func (export "apply") (param i32 i32) (result i32)
      local.get 0 local.get 1 call $ok)
    (func (export "unfold") (param $request i32) (param i32) (result i32)
      (local $out i32) (local $state-len i32) (local $from i64)
      i32.const 8 i32.const 40
      call $alloc
      local.set $out
      local.get $request i32.const 4 i32.add i32.load local.set $state-len
      local.get $request i32.const 8 i32.add local.get $state-len i32.add
      i64.load local.set $from
      ;; "NES1", step=120, next-state=[old+1], one event.
      local.get $out i32.const 0x3153454e i32.store
      local.get $out i32.const 4 i32.add i64.const 120 i64.store
      local.get $out i32.const 12 i32.add i32.const 1 i32.store
      local.get $out i32.const 16 i32.add
      local.get $request i32.const 8 i32.add i32.load8_u i32.const 1 i32.add
      i32.store8
      local.get $out i32.const 17 i32.add i32.const 1 i32.store
      local.get $out i32.const 21 i32.add local.get $from i64.store
      local.get $out i32.const 29 i32.add i64.const 60 i64.store
      local.get $out i32.const 37 i32.add
      local.get $request i32.const 8 i32.add i32.load8_u i32.const 60 i32.add
      i32.store8
      local.get $out i32.const 38 i32.add i32.const 100 i32.store8
      local.get $out i32.const 39 i32.add i32.const 0 i32.store8
      local.get $out i32.const 40 call $ok)
  )
  (core instance $instance (instantiate $module))
  (alias core export $instance "memory" (core memory $memory))
  (alias core export $instance "cabi_realloc" (core func $realloc))
  (alias core export $instance "apply" (core func $apply-core))
  (alias core export $instance "unfold" (core func $unfold-core))
  (type $call-type
    (func (param "request" (list u8))
          (result (result (list u8) (error string)))))
  (func $apply (type $call-type)
    (canon lift (core func $apply-core) (memory $memory) (realloc $realloc)))
  (func $unfold (type $call-type)
    (canon lift (core func $unfold-core) (memory $memory) (realloc $realloc)))
  (export "apply" (func $apply))
  (export "unfold" (func $unfold))
)
