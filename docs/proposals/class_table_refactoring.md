# Class Table Refactoring Proposal

## Context

The current `ClassTable<T>` implementation relies on a `HashMap<String, JSClass<T>>`. This structure enforces that all registered classes share the same generic type `T`.

With the upcoming changes to `JSClass` where it will strictly enforce its generic contract (e.g., `JSClass<ParsedUrl>`, `JSClass<InnerTextDecoder>`), the current generic `ClassTable<T>` will no longer suffice. `Runtime` needs to manage a heterogeneous collection of classes (classes with different underlying Rust types).

## Problem

- **Heterogeneous Types**: `UrlRecord` might map to `JSClass<ParsedUrl>`, while `EncodingTextDecoder` might map to `JSClass<InnerTextDecoder>`. A standard `HashMap` cannot store these different types directly.
- **Type Safety**: Consumers like `UrlRecord::constructor` need to retrieve the specific `JSClass<ParsedUrl>` from the table to instantiate objects correctly.

## Proposed Solution: Type-Erased Registry

We will refactor `ClassTable` to use **Type Erasure** via trait objects (`Box<dyn Trait>`) and `std::any::Any` for safe downcasting.

### 1. Define a Common Trait

We need a trait that all `JSClass<T>` instances implement. This trait allows us to perform common operations (like registration) without knowing the specific `T`.

```rust
use std::any::Any;
use rust_jsc::{JSClass, JSContext, JSResult};

/// A trait for type-erased JSClass access.
pub trait AnyJSClass: Any {
    /// Allows downcasting back to the concrete JSClass<T>
    fn as_any(&self) -> &dyn Any;

    /// Common operation required by Runtime
    fn register(&self, ctx: &JSContext) -> JSResult<()>;
    
    /// Optional: Get the class name for debugging/listing
    fn name(&self) -> &str;
}

// Implement for all T
impl<T: 'static> AnyJSClass for JSClass<T> {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn register(&self, ctx: &JSContext) -> JSResult<()> {
        self.register(ctx)
    }

    fn name(&self) -> &str {
        self.name()
    }
}
```

### 2. Update `ClassTable` Structure

Remove the generic `T` from `ClassTable`. Store the classes as `Box<dyn AnyJSClass>`.

```rust
use std::collections::HashMap;

#[derive(Default)]
pub struct ClassTable {
    // Store type-erased classes
    classes: HashMap<String, Box<dyn AnyJSClass>>,
}

impl ClassTable {
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert any JSClass<T>. T must be 'static.
    pub fn insert<T: 'static>(&mut self, class: JSClass<T>) {
        self.classes.insert(class.name().to_string(), Box::new(class));
    }

    /// Retrieve a specific JSClass<T>.
    /// Returns None if the class is missing OR if the type T does not match.
    pub fn get<T: 'static>(&self, name: &str) -> Option<&JSClass<T>> {
        self.classes
            .get(name)
            .and_then(|boxed| boxed.as_any().downcast_ref::<JSClass<T>>())
    }

    pub fn contains(&self, name: &str) -> bool {
        self.classes.contains_key(name)
    }

    pub fn register(&mut self, ctx: &JSContext) {
        for class in self.classes.values() {
            // We can call register without knowing T
            class.register(ctx).unwrap();
        }
    }
    
    // ... implement other methods like remove, clear, len ...
}
```

### 3. Usage Example

**Registration (Runtime):**

```rust
// In Runtime::init_class
// No changes needed to the call site if init_class accepts &mut ClassTable
UrlRecord::init_class(&mut class_table).expect("...");
```

**Implementation in Class (e.g., `UrlRecord`):**

```rust
// In kedo_web/http/url_record.rs

impl UrlRecord {
    pub fn init_class(manager: &mut ClassTable) -> Result<(), ClassError> {
        let builder = JSClass::builder(Self::CLASS_NAME);
        let class: JSClass<ParsedUrl> = builder
            // ... build configuration
            .build()?;

        manager.insert(class); // T is inferred as ParsedUrl
        Ok(())
    }
    
    // ...
    
    #[constructor]
    fn constructor(ctx: JSContext, ...) -> JSResult<JSValue> {
        let state = downcast_state(&ctx);
        // Explicitly request JSClass<ParsedUrl>
        let class = state.classes()
            .get::<ParsedUrl>(UrlRecord::CLASS_NAME)
            .expect("Class mismatch or not found");
            
        // Now we have the correctly typed class to create an object
        let object = class.object::<ParsedUrl>(&ctx, Some(Box::new(parsed_url)));
        // ...
    }
}
```

### Benefits

1.  **Scalability**: Supports any number of classes with unique generic types.
2.  **Standard Pattern**: Uses Rust's standard `Any` trait for type-safe dynamism.
3.  **Minimal API Breakage**: `insert` and `get` signatures change slightly (generic moved to method), but the logical flow remains the same.

### Migration Steps

1.  Modify `@packages/kedo_core/class_table.rs` to implement the `AnyJSClass` trait and the new `ClassTable` struct.
2.  Update `@packages/kedo_runtime/src/runtime.rs` to remove the generic instantiation `ClassTable::new()`.
3.  Update class implementations (`UrlRecord`, `EncodingTextDecoder`, etc.) to specify the type `T` when calling `.get::<T>()` or ensure inference works.
