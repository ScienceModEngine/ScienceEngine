# Status effects

Buffs, debuffs and traits are rows of the game's `DT_BuffsDebuffs` table: a name, a description, an icon, stat changes, how long they last and how they stack. `science::status` gives them to players and NPCs and adds new ones.

```
use science::status;

status::apply(Target.object(), "Buff_Passive", Some(60.0));
let Effects = status::active(Target.object());
```

| Call | Does |
| --- | --- |
| `status::apply(Target, Row, Seconds)` | server: gives a status effect to a player or NPC; `None` keeps the row's own duration |
| `status::remove(Target, Row)` | server: removes it, the whole stack |
| `status::active(Target)` | the status effects it has now (works on every machine) |
| `status::has(Target, Row)` | whether it has one |
| `status::all()`, `exists`, `row`, `displayName` | the table |

Players and NPCs also have `addStatus`, `removeStatus` and `hasStatus`.

## Effects over time

`status::onTick(Row, |Player| ...)` runs every second on the server for each player who has the status. `status::regenerate(Row, PerSecond)` uses it to heal: each second the most wounded limb gets `PerSecond` health back.

```
status::regenerate("my_happy", 1.0);
```

## New status effects

A status's icon is the row's `Icon` field; see [Icons and images](icons.md) for setting it and for mod images.

```
fn setup() {
    status::define("mymod_focus", "Buff_SteamPowered")
        .map(|Effect| Effect.name("Focused").description("Thinking clearly.").register());
}
```

`status::define(Name, From)` copies an existing row; `status::edit(Row)` changes one of the game's. Both give a `StatusDefinition` with `name`, `description`, `edit(|Row| ...)` for any other field, and `register()`. Call them in an `onTables` setup in a `Both` mod. The stat changes live in the row's `StatModifierMap`; copying a row with the effect you want is the easy way to get one.
