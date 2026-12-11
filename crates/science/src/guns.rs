use crate::items::{self, ItemDefinition};
use crate::table::Value;
use crate::{Event, Mod, PatchId, net};

const HitscanRequest: &str = "Abiotic_PlayerCharacter_C:Request_RangedAttack";
const ProjectileRequest: &str = "Abiotic_PlayerCharacter_C:Request_FireProjectileWeapon";

pub struct GunDefinition {
    Item: ItemDefinition,
}

pub fn define(Name: &str, From: &str) -> Option<GunDefinition> {
    items::define(Name, From).map(|Item| GunDefinition { Item })
}

pub fn edit(Name: &str) -> Option<GunDefinition> {
    define(Name, Name)
}

impl GunDefinition {
    fn data(self, Run: impl FnOnce(&mut Value)) -> Self {
        GunDefinition { Item: self.Item.weapon(Run) }
    }

    pub fn item(self, Edit: impl FnOnce(ItemDefinition) -> ItemDefinition) -> Self {
        GunDefinition { Item: Edit(self.Item) }
    }

    pub fn damage(self, PerHit: f64) -> Self {
        self.data(|Data| {
            Data.setNumber("DamagePerHit", PerHit);
        })
    }

    pub fn interval(self, Seconds: f64) -> Self {
        self.data(|Data| {
            Data.setNumber("TimeBetweenShots", Seconds);
        })
    }

    pub fn burst(self, Shots: i32) -> Self {
        self.data(|Data| {
            Data.setNumber("BurstFireCount", f64::from(Shots));
        })
    }

    pub fn pellets(self, Count: i32) -> Self {
        self.data(|Data| {
            Data.setNumber("PelletCount", f64::from(Count));
        })
    }

    pub fn spread(self, Min: f64, Max: f64) -> Self {
        self.data(|Data| {
            Data.setNumber("BulletSpread_Min", Min);
            Data.setNumber("BulletSpread_Max", Max);
        })
    }

    pub fn range(self, Distance: f64) -> Self {
        self.data(|Data| {
            Data.setNumber("MaximumHitscanRange", Distance);
        })
    }

    pub fn aimCorrection(self, Degrees: f64) -> Self {
        self.data(|Data| {
            Data.setNumber("MaxAimCorrection", Degrees);
        })
    }

    pub fn recoil(self, Amount: f64) -> Self {
        self.data(|Data| {
            Data.setNumber("RecoilAmount", Amount);
        })
    }

    pub fn magazine(self, Size: i32) -> Self {
        self.data(|Data| {
            Data.setNumber("MagazineSize", f64::from(Size));
        })
    }

    pub fn ammo(self, Items: &[&str]) -> Self {
        self.data(|Data| {
            if let Some(First) = Items.first() {
                Data.setRowName("AmmoType", First);
            }
            Data.setHandles("AmmoTypes", Items);
            Data.setBool("RequireAmmo", !Items.is_empty());
        })
    }

    pub fn infiniteAmmo(self) -> Self {
        self.data(|Data| {
            Data.setBool("RequireAmmo", false);
        })
    }

    pub fn hitscan(self, DamageType: &str) -> Self {
        self.data(|Data| {
            Data.setAsset("DamageType_Hitscan", DamageType);
            Data.setAsset("OptionalProjectileToFire", "");
        })
    }

    pub fn projectile(self, Class: &str) -> Self {
        self.data(|Data| {
            Data.setAsset("OptionalProjectileToFire", Class);
        })
    }

    pub fn fireSound(self, Path: &str) -> Self {
        self.data(|Data| {
            Data.setAsset("FireSound", Path);
        })
    }

    pub fn tracerEvery(self, Shots: i32) -> Self {
        self.data(|Data| {
            Data.setNumber("TracerPerShots", f64::from(Shots));
        })
    }

    pub fn loudness(self, Value: f64) -> Self {
        self.data(|Data| {
            Data.setNumber("LoudnessOnPrimaryUse", Value);
        })
    }

    pub fn debuffs(self, Rows: &[&str]) -> Self {
        self.data(|Data| {
            Data.setHandles("DebuffsToApply", Rows);
        })
    }

    pub fn weapon(self, Edit: impl FnOnce(&mut Value)) -> Self {
        self.data(Edit)
    }

    pub fn register(self) -> bool {
        self.Item.register()
    }
}

pub struct FireEvent {
    pub Shooter: crate::player::Player,
    pub Projectile: bool,
    pub Cancel: bool,
}

pub fn onFire(Science: &Mod, Handler: impl Fn(&mut FireEvent) + Send + Sync + 'static) -> [PatchId; 2] {
    let Shared = std::sync::Arc::new(Handler);
    let Make = |Projectile: bool| {
        let Run = Shared.clone();
        move |Event: &mut Event| {
            if !net::isServer() {
                Event.callOriginal();
                return;
            }
            let Some(Shooter) = Event.object().map(crate::player::Player) else {
                Event.callOriginal();
                return;
            };
            let mut Fired = FireEvent { Shooter, Projectile, Cancel: false };
            Run(&mut Fired);
            if !Fired.Cancel {
                Event.callOriginal();
            }
        }
    };
    [Science.overrideEvent(HitscanRequest, Make(false)), Science.overrideEvent(ProjectileRequest, Make(true))]
}
