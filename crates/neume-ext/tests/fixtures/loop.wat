(component
  (core module $module
    (memory (export "memory") 1)
    (func (export "cabi_realloc") (param i32 i32 i32 i32) (result i32)
      i32.const 1024)
    (func (export "apply") (param i32 i32) (result i32)
      (loop $forever
        br $forever)
      unreachable)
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
