(component
  (core module $module
    (memory (export "memory") 2)
    (global $heap (mut i32) (i32.const 65536))

    (func $alloc (param $align i32) (param $size i32) (result i32)
      (local $result i32)
      global.get $heap
      local.get $align
      i32.const 1
      i32.sub
      i32.add
      i32.const 0
      local.get $align
      i32.sub
      i32.and
      local.tee $result
      local.get $size
      i32.add
      global.set $heap
      local.get $result)

    (func (export "cabi_realloc")
      (param i32 i32 i32 i32) (result i32)
      local.get 2
      local.get 3
      call $alloc)

    ;; Decode NEX1 just far enough to find events, then apply the first Int
    ;; argument exactly like Pattern<MidiEvent>::transpose.
    (func (export "apply") (param $ptr i32) (param $len i32) (result i32)
      (local $cursor i32) (local $amount i32) (local $count i32)
      (local $index i32) (local $pitch i32) (local $ret i32)

      local.get $ptr
      i32.const 8
      i32.add
      local.get $ptr
      i32.const 4
      i32.add
      i32.load
      i32.add
      local.set $cursor

      local.get $cursor
      i32.const 5
      i32.add
      i32.load
      local.set $amount
      local.get $cursor
      i32.const 9
      i32.add
      local.set $cursor

      ;; Fixed ctx fields through channel.
      local.get $cursor
      i32.const 21
      i32.add
      local.set $cursor
      ;; voice string
      local.get $cursor
      i32.load
      local.get $cursor
      i32.const 4
      i32.add
      i32.add
      local.set $cursor
      ;; seed + optional flag
      local.get $cursor
      i32.const 9
      i32.add
      local.set $cursor
      ;; harmony string
      local.get $cursor
      i32.load
      local.get $cursor
      i32.const 4
      i32.add
      i32.add
      local.set $cursor
      ;; pattern name
      local.get $cursor
      i32.load
      local.get $cursor
      i32.const 4
      i32.add
      i32.add
      local.set $cursor

      local.get $cursor
      i32.load
      local.set $count
      local.get $cursor
      i32.const 4
      i32.add
      local.set $cursor

      (block $done
        (loop $events
          local.get $index
          local.get $count
          i32.ge_u
          br_if $done
          local.get $cursor
          i32.const 16
          i32.add
          i32.load8_u
          local.get $amount
          i32.add
          local.tee $pitch
          i32.const 0
          i32.lt_s
          if
            i32.const 0
            local.set $pitch
          end
          local.get $pitch
          i32.const 127
          i32.gt_s
          if
            i32.const 127
            local.set $pitch
          end
          local.get $cursor
          i32.const 16
          i32.add
          local.get $pitch
          i32.store8
          local.get $cursor
          i32.const 19
          i32.add
          local.set $cursor
          local.get $index
          i32.const 1
          i32.add
          local.set $index
          br $events))

      i32.const 4
      i32.const 12
      call $alloc
      local.tee $ret
      i32.const 0
      i32.store
      local.get $ret
      i32.const 4
      i32.add
      local.get $ptr
      i32.store
      local.get $ret
      i32.const 8
      i32.add
      local.get $len
      i32.store
      local.get $ret)
  )

  (core instance $instance (instantiate $module))
  (alias core export $instance "memory" (core memory $memory))
  (alias core export $instance "cabi_realloc" (core func $realloc))
  (alias core export $instance "apply" (core func $apply-core))
  (type $apply-type
    (func (param "request" (list u8))
          (result (result (list u8) (error string)))))
  (func $apply (type $apply-type)
    (canon lift (core func $apply-core)
      (memory $memory)
      (realloc $realloc)))
  (export "apply" (func $apply))
)
