# Guns and projectiles

## Guns

A gun is an item whose row has weapon data. `science::guns` copies a gun and changes how it shoots; the copy keeps the original's model, animations and sounds.

```
fn setup() {
    guns::define("mymod_burst_rifle", "rifle_assault")
        .map(|Gun| Gun.item(|Item| Item.name("Burst Rifle")).damage(40.0).burst(3).interval(0.4).magazine(30).register());
}
```

| Call | Changes |
| --- | --- |
| `damage(PerHit)` | damage of each bullet or projectile |
| `interval(Seconds)`, `burst(Shots)`, `pellets(Count)` | fire rate, shots per trigger pull, pellets per shot |
| `spread(Min, Max)`, `range(Distance)`, `aimCorrection(Degrees)`, `recoil(Amount)` | accuracy and reach |
| `magazine(Size)`, `ammo(Items)`, `infiniteAmmo()` | ammunition |
| `hitscan(DamageType)` | instant bullets with this damage type |
| `projectile(Class)` | fires a projectile class instead, for example `/Game/Blueprints/Projectiles/Projectile_CrossbowBolt.Projectile_CrossbowBolt_C` |
| `fireSound(Path)`, `tracerEvery(Shots)`, `loudness(Value)` | sound, tracers, how far enemies hear it |
| `debuffs(Rows)` | status effects each hit gives |
| `item(Edit)`, `weapon(Edit)` | the item ([items](items.md)) and any other weapon field |

`guns::define` and `guns::edit` run in an `onTables` setup in a `Both` mod: the server uses the damage and ammunition, each player's game the fire rate, spread and sound.

`guns::onFire(&Mod, |Fire| ...)` runs on the server when a player shoots; set `Fire.Cancel` to stop the shot (no ammunition is used).

## Projectiles

`science::projectiles` fires the game's projectiles from code, on the server; every player sees them.

```
let Shot = projectiles::fire(Kind::Row("projectile_bolt"), From, Direction, Some(4000.0), 50.0, Some(Shooter));
projectiles::explode(At, 300.0, 100.0, 500.0, "/Game/Blueprints/DamageTypes/DamageType_Explosive.DamageType_Explosive_C", None);
```

| Call | Does |
| --- | --- |
| `projectiles::fire(Kind, From, Direction, Speed, Damage, Owner)` | spawns a projectile; `Kind::Row` takes a row of `DT_Projectiles`, `Kind::Class` a projectile class; the owner gets the kill credit |
| `projectiles::explode(At, Damage, Inner, Outer, DamageType, Causer)` | radial damage, as explosions do |
| `projectiles::defineRow(Name, From, Edit)` | a new projectile row (speed, gravity, mesh, effects) in an `onTables` setup |
| `projectiles::onSpawn(&Mod, Run)` | runs when any projectile starts, on every machine, before it reads its row |
| `projectiles::onHit(&Mod, Run)` | runs on the server when a projectile hits; change `Hit.Damage` or set `Hit.Cancel` |

A `Projectile` has `damage`, `setDamage`, `row`, `location`, `velocity`, `owner`, `setHoming(Target)`, `detonate` (grenades) and `destroy`.

Bullets of hitscan guns are not projectiles: change their damage with a damage hook, for example a creature [behaviour](npcs.md)'s `onDamage`.
