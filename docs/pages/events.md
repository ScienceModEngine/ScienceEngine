# Events

Unreal runs blueprint events and many engine functions through one function, `ProcessEvent`. SCIENCE! hooks it, so a mod can patch any event by name.

## Which calls can be patched

SCIENCE! hooks both ways a blueprint function runs: `ProcessEvent`, for calls that start in engine code (input, widget events, timers, `BeginPlay`, `Tick`, `Construct`, delegates, network calls), and the blueprint interpreter, for blueprint functions called from other blueprint functions. So a patch on a blueprint function runs whoever calls it.

Two limits remain for calls between blueprints: a handler can read and change the parameters going in, but changing an output parameter does not reach the caller, and C++ functions called from blueprints are not patched (they are not blueprint functions). Use `watch` in the console to see which events run through `ProcessEvent`.

`Event::object()` is the object the function runs on, and `paramValue(Name)` gives a struct parameter as a [value](tables.md).

## Patch modes

| Mode | Effect |
| --- | --- |
| Extend | The original runs, then your handler |
| Override | Your handler runs instead. Call `callOriginal()` to run the original from inside it |
| Remove | Nothing runs |

```
Science.removeEvent("W_MainMenu_Initial_C:BndEvt__W_MainMenuButton_Quit_*");

Science.extendEvent("Abiotic_PlayerCharacter_C:ReceiveBeginPlay", |Call| {
    science::info("player spawned");
});

Science.overrideEvent(TitleButton::Settings, |Call| {
    science::info("settings opened");
    Call.callOriginal();
});
```

The generic form takes a `Mode`:

```
Science.patchEvent(Target, Mode::Override(Box::new(|Call| { ... })));
```

## Targets

A target is `Class:Function`, for example `W_MainMenu_Initial_C:Construct`. A target without `:` matches the function name on any class. `*` matches any run of characters.

| Target | Matches |
| --- | --- |
| `W_MainMenu_Initial_C:Construct` | One function |
| `Construct` | `Construct` on every class |
| `*:InpActEvt_Jump_*` | Every jump input event |

Use the console commands `watch` and `events` to find names. The [Catalog](catalog.md) has ready-made targets.

## Parameters

Inside a handler, parameters are read and written by name. Changing them before `callOriginal()` runs the original with the new values.

```
Science.overrideEvent("SomeClass_C:SetHealth", |Call| {
    if let Some(Value) = Call.param::<f32>("NewHealth") {
        Call.setParam("NewHealth", Value * 2.0);
    }
    Call.callOriginal();
});
```

`param` and `setParam` check the size of the type against the parameter. Use `params <event>` in the console to see names, types and offsets. A function's return value is the parameter named `ReturnValue`.

## Several patches on one event

Patches on the same event form a chain in the order they were added. `callOriginal()` runs the next patch in the chain, and the last one runs the game's code. A Remove patch stops the chain at that point.

## Other calls

| Call | Returns |
| --- | --- |
| `Call.target()` | `Class:Function` |
| `Call.functionName()` | The function name |
| `Call.objectName()` | The name of the object the event ran on |
| `Call.source()` | The identity of the patch that is running |
| `Science.unpatch(Id)` | Removes a patch. Every patch call returns its id |
