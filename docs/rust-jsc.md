# Memory Management and API Safety

Rust-JSC provides a safe and ergonomic wrapper around the JavaScriptCore (JSC) C API. One of the biggest challenges when bridging Rust and C is managing memory and ensuring type safety, especially when attaching Rust data to JavaScript objects.

This document explains the safety guarantees provided by Rust-JSC, how memory is managed, and how to safely attach Rust data to JavaScript objects and contexts.

## The Problem: Type Confusion and Use-After-Free

In the JSC C API, you can attach arbitrary data to a `JSObject` or a `JSContext` using a `void*` pointer (often called "private data" or "shared data"). 

```c
// C API example
JSObjectSetPrivate(object, my_rust_pointer);
void* ptr = JSObjectGetPrivate(object);
```

In Rust, this is highly unsafe. If you store a `Box<String>` but later try to read it as a `Box<i32>`, you will cause Undefined Behavior (UB) due to type confusion. Furthermore, if the JavaScript garbage collector frees the object, or if you manually take ownership of the data and free it, any remaining Rust references to that data will become dangling pointers, leading to Use-After-Free (UAF) vulnerabilities.

## The Solution: `PrivateDataWrapper` and `TypedData<T>`

To solve these issues, Rust-JSC introduces a type-safe wrapper for all private and shared data: `PrivateDataWrapper`.

Under the hood, when you attach Rust data to a JSC object or context, Rust-JSC does not just store the raw pointer. Instead, it wraps your data in a `TypedData<T>` struct:

```rust
#[repr(C)]
struct TypedData<T> {
    type_id: TypeId,
    data: T,
}
```

This struct is allocated on the heap, and the raw pointer to this allocation is given to JSC. 

### 1. Type Safety via `TypeId`

Because `TypedData<T>` is `#[repr(C)]`, the `type_id` is always at the very beginning of the allocation. When you attempt to retrieve the data, Rust-JSC first reads the `TypeId` and compares it to the type you are requesting.

- If the types match, you get a safe reference to your data.
- If the types do not match, Rust-JSC returns `None`.

This completely eliminates type confusion. You can safely attempt to downcast the private data without risking UB.

### 2. Memory Safety and Ownership

Rust-JSC provides several methods to interact with attached data:

- **`get_shared_data<T>` / `get_private_data<T>`**: Returns an immutable reference `&T`. This is safe because the data is owned by the JSC object/context and will remain alive as long as the object/context is alive.
- **`get_shared_data_mut<T>` / `get_private_data_mut<T>`**: Returns a mutable reference `&mut T`. **This is `unsafe`**. You must guarantee that no other references to this data exist at the same time, otherwise you violate Rust's aliasing rules.
- **`take_shared_data<T>` / `take_private_data<T>`**: Takes ownership of the data, removing it from the JSC object/context and returning it to you. **This is `unsafe`** because if you have previously obtained references to this data, taking ownership will free the backing memory, turning those references into dangling pointers.

### Recommended Pattern: Interior Mutability

Because `get_private_data_mut` is `unsafe` and requires strict aliasing guarantees, the recommended way to mutate attached Rust data is to use **interior mutability** with types like `RefCell` or `Mutex`.

```rust
use std::cell::RefCell;
use rust_jsc::{JSContext, JSClass};

let ctx = JSContext::new();
let class = JSClass::builder("MyClass").build::<RefCell<i32>>().unwrap();
let obj = class.object(&ctx, Some(RefCell::new(0)));

// Safe mutation without `unsafe` blocks!
let cell = obj.get_private_data::<RefCell<i32>>().unwrap();
*cell.borrow_mut() += 1;

assert_eq!(*cell.borrow(), 1);
```

By using `RefCell`, you rely on safe runtime borrow checking instead of `unsafe` blocks, completely avoiding the risk of UB.

## JSContext Shared Data

A `JSContext` can hold a single piece of shared data. This is useful for storing application state that needs to be accessible from anywhere within the JavaScript execution context.

```rust
struct AppState {
    counter: u32,
}

let ctx = JSContext::new();
ctx.set_shared_data(AppState { counter: 0 });

let state = ctx.get_shared_data::<AppState>().unwrap();
assert_eq!(state.counter, 0);
```

**Important Note on Memory Leaks**: Unlike `JSObject`, a `JSContext` does not have a finalizer callback when it is destroyed. This means that any shared data you attach to a `JSContext` will **leak memory** unless you manually free it before the context is destroyed.

To prevent memory leaks, you must call `take_shared_data<T>()` or `drop_shared_data<T>()` when you are done with the context:

```rust
// Clean up the shared data before dropping the context
unsafe { ctx.drop_shared_data::<AppState>() };
```

## JSObject Private Data

Objects created from a custom `JSClass` can hold private data. The type of this data is strictly bound to the `JSClass` definition. See the [JSClass Documentation](jsclass.md) for more details.


----------

# JSClass and Custom Objects

In JavaScriptCore, a `JSClass` acts as a blueprint for creating custom JavaScript objects that are backed by native code. Rust-JSC provides a safe and ergonomic `JSClassBuilder` to define these classes and attach Rust data to the resulting objects.

## Defining a JSClass

To create a custom class, use `JSClass::builder()`. You must specify the type of the Rust data that will be attached to instances of this class using the `.build::<T>()` method.

```rust
use rust_jsc::{JSClass, JSContext};

// Define a class that will hold a `String` as its private data
let class = JSClass::builder("Greeter")
    .build::<String>()
    .expect("Failed to build class");
```

### The `type_id` Binding

When you call `.build::<T>()`, Rust-JSC internally records the `TypeId` of `T` inside the `JSClass`. This ensures that any object created from this class is strictly bound to the type `T`. 

This is a crucial safety feature: it prevents you from accidentally attaching an `i32` to an object that was created from a class expecting a `String`.

## Creating Objects

Once you have a `JSClass`, you can instantiate objects from it using the `.object()` method. You can optionally provide the initial Rust data to attach to the object.

```rust
let ctx = JSContext::new();

// Create an object and attach a String to it
let obj = class.object::<String>(&ctx, Some(String::from("Hello, World!")));
```

If you try to pass data of the wrong type, the compiler will reject it.

## Accessing Private Data

You can retrieve the attached Rust data using the `get_private_data` methods on `JSObject`. Thanks to the `PrivateDataWrapper` architecture, this is completely type-safe.

```rust
// Safe immutable access
let greeting = obj.get_private_data::<String>().unwrap();
assert_eq!(greeting, "Hello, World!");

// Wrong type returns None instead of causing UB
assert!(obj.get_private_data::<i32>().is_none());
```

### Mutating Private Data

To mutate the data, you have two options:

1. **Unsafe Mutable Reference**: Use `get_private_data_mut::<T>()`. You must manually guarantee that no other references to this data exist.
2. **Safe Interior Mutability (Recommended)**: Wrap your data in a `RefCell` or `Mutex` when defining the class.

```rust
use std::cell::RefCell;

let class = JSClass::builder("Counter")
    .build::<RefCell<i32>>()
    .unwrap();

let obj = class.object(&ctx, Some(RefCell::new(0)));

// Safe mutation!
*obj.get_private_data::<RefCell<i32>>().unwrap().borrow_mut() += 1;
```

## Callbacks and Methods

You can attach native Rust functions to your class to act as methods, constructors, or property getters/setters.

```rust
use rust_jsc::{JSContext, JSObject, JSValue, JSResult};
use rust_jsc_macros::constructor;

#[constructor]
fn my_constructor(
    ctx: JSContext,
    this: JSObject,
    arguments: &[JSValue],
) -> JSResult<JSValue> {
    // Initialize the object
    Ok(this.into())
}

let class = JSClass::builder("MyClass")
    .call_as_constructor(Some(my_constructor))
    .build::<()>()
    .unwrap();
```

When these callbacks are invoked by JavaScript, you can safely extract the `this` object and access its private Rust data to perform native operations.

## Garbage Collection and Finalization

When the JavaScript garbage collector destroys an object, Rust-JSC automatically intercepts the finalization event. It safely drops the attached `TypedData<T>`, ensuring that your Rust destructors are run and no memory is leaked.

You do not need to manually implement a `finalize` callback just to free your Rust data; Rust-JSC handles this automatically based on the `T` you provided to `.build::<T>()`.
