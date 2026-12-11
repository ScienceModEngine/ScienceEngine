# Engine access

The `science::engine` module gives mods direct access to the engine, without a SCIENCE! feature in between. Use it for anything SCIENCE! has no wrapper for yet.

> Engine access is unchecked. A wrong type, offset or signature crashes the game. Crash reports still name the mod.

## Objects

Path forms (`/Game`, `_C`, `/Script`, `Default__`): [Finding game assets](game-paths.md).

```
use science::engine::Object;

let Settings = Object::find("/Script/Engine.Default__InputSettings").unwrap();
let Time = Settings.get::<f32>("DoubleClickTime");
Settings.set::<f32>("DoubleClickTime", 0.3);
let Fullscreen = Settings.getBool("bAltEnterTogglesFullscreen");
```

| Call | Does |
| --- | --- |
| `Object::find(Path)` | Finds a loaded object by its full path |
| `Object::findOf(Class, Path)` | Same, limited to a class path such as `/Script/Engine.DataTable` |
| `Object::load(Class, Path)` | Finds or loads an asset |
| `name()`, `className()`, `class()`, `outer()` | Object identity |
| `get::<T>(Name)`, `set::<T>(Name, Value)` | Reads or writes a property by name, including inherited ones |
| `getBool`, `setBool` | Bool properties, including bitfield bools |
| `getString`, `getName` | `FString` and `FName` properties |
| `property(Name)` | Offset, size, flags and type name of a property |

`Default__<Class>` is the class default object. Static functions are called on it.

## Calling functions

```
let Library = Object::find("/Script/Engine.Default__KismetSystemLibrary").unwrap();
let mut Result = Library.call("GetEngineVersion", |_| {}).unwrap();
let Version = Result.getString("ReturnValue");

Widget.call("SetVisibility", |Params| {
    Params.set::<u8>("InVisibility", 1);
});
```

`call` looks up a `UFunction` by name on the object's class, fills a parameter block, and runs it through `ProcessEvent`. Event patches from other mods apply to these calls.

| Params call | Sets or reads |
| --- | --- |
| `set::<T>`, `get::<T>` | Plain values: numbers, enums, pointers, structs of plain values |
| `setBool`, `getBool` | Bools |
| `setString`, `getString` | `FString` |
| `setText` | `FText` |
| `setName`, `getName` | `FName` |
| `setObject`, `getObject` | Object pointers |

The return value is the parameter named `ReturnValue`. Parameters are released when the `Params` value is dropped.

Engine calls must run on the game thread. Keybinds, event and key handlers already run there. From anywhere else use `runOnGameThread`.

## Game thread

```
engine::runOnGameThread(|| {
    science::info("runs on the game thread");
});
let OnIt = engine::isGameThread();
```

## Native functions

Any function in the game's program database can be found by name and called directly.

```
type GetPlayerController = unsafe extern "system" fn(usize, i32) -> usize;

let Address = engine::symbol("UGameplayStatics::GetPlayerController");
let Call = unsafe { engine::native::<GetPlayerController>("UGameplayStatics::GetPlayerController") };
```

| Name form | Example |
| --- | --- |
| `Class::Function` | `UGameplayStatics::GetPlayerController` |
| Global function | `StaticFindObject` |
| Full decorated name | `?ProcessEvent@UObject@@UEAAXPEAVUFunction@@PEAX@Z` |

If a short name has overloads, the lookup fails and the log lists the decorated names to choose from. The first lookup of a name reads the database (about half a second). Results are cached per game build. `cargo xtask symbols <text>` searches the database from the command line.

Write the function type to match the engine's x64 calling convention: `this` first for member functions, a hidden result pointer after `this` for functions that return a struct.

## Native hooks

```
static Original: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn replacement(This: usize) {
    let Call: unsafe extern "system" fn(usize) = unsafe { std::mem::transmute(Original.load(Ordering::SeqCst)) };
    unsafe { Call(This) };
}

let Target = engine::symbol("SomeClass::SomeFunction").unwrap();
unsafe { engine::hook(Target, replacement as *const () as usize, &Original) };
```

`hook` writes an inline detour. `Original` holds the address that runs the original function. It is set before the hook goes live.

## World and console

`science::engine::world()` returns the current world, to pass as the world context to library functions. `science::engine::consoleCommand(Text)` runs an engine console command, such as `open 127.0.0.1:7777`. Both are available from `Start` on.

## Other

| Call | Returns |
| --- | --- |
| `engine::imageBase()` | Where the game executable is loaded |
| `engine::makeName(Text)`, `engine::nameText(Name)` | `FName` from and to text |
| `engine::property(Struct, Name)`, `engine::structSize(Struct)` | Reflection on any struct, class or function |
| `engine::readString(Address)` | Text of an `FString` at an address |

## Raw access

`science::raw` is the engine with no wrappers, for building your own libraries or reaching something SCIENCE! has no call for. It works on plain addresses and reflection data; nothing checks what you do with them.

| Call | Does |
| --- | --- |
| `raw::fields(Struct)`, `raw::allFields(Struct)` | the properties of a class or struct (`allFields` adds its parents): `Name`, `Type` (`IntProperty`, `StructProperty`...), `Offset`, `Size`, `ArrayDim`, `Flags`, `BitMask` (bools) and `Pointer` (the `FProperty`) |
| `raw::functions(Class)`, `raw::allFunctions(Class)` | the class's `UFunction`s, with or without its parents'. `raw::children(Struct)` lists every child field object |
| `raw::superOf(Struct)` | the parent class or struct |
| `raw::isAlive(Object)` | whether a pointer is still a live object (not freed by the garbage collector) |
| `raw::call(Object, Function, Params)` | `ProcessEvent` with a parameter block you built yourself (`engine::structSize(Function)` bytes) |
| `raw::create(Class, Outer)` | a new object of any class, in the transient package when `Outer` is `None` |
| `raw::read::<T>(Address)`, `raw::write(Address, Value)` | plain memory |
| `raw::patch(Address, Bytes)` | writes over protected memory, such as code or a virtual table, with the other threads paused |
| `raw::vtable(Object)`, `raw::virtualAt(Object, Slot)` | an object's virtual table and the function in one slot |
| `raw::replaceVirtual(Object, Slot, Replacement)` | points one virtual table slot at your function and returns the old one. The table is shared, so this changes every object of that class |
| `raw::global(Symbol)` | the value stored in a global, such as `raw::global("GEngine")` |
| `raw::symbol`, `native`, `hook`, `imageBase`, `makeName`, `nameText`, `structSize`, `readString`, `runOnGameThread`, `isGameThread` | the same calls as above, gathered in one place |

```
use science::{engine::Object, raw};

let Actor = Object::find("/Script/Engine.Actor").unwrap();
for Field in raw::allFields(Actor) {
    science::info(&format!("{} {} at {:#x}", Field.Type, Field.Name, Field.Offset));
}
```

Everything that reads memory is `unsafe`. Call engine functions from the game thread (`runOnGameThread`). Offsets and virtual slots change between game builds; look them up at run time (`fields`, `symbol`) rather than writing numbers into your mod. These calls need SCIENCE! 0.1.14 (mod ABI 15).
