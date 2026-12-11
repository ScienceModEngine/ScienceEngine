use crate::engine::Object;
use crate::table::Value;

const MeshComponentClass: &str = "/Script/Engine.StaticMeshComponent";
const SkeletalComponentClass: &str = "/Script/Engine.SkeletalMeshComponent";
const KeepRelative: u8 = 0;
const SnapToTarget: u8 = 2;
const Movable: u8 = 2;
const NoCollision: u8 = 0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub Rotation: [f64; 4],
    pub Translation: [f64; 3],
    pub Scale: [f64; 3],
}

fn multiply(Left: [f64; 4], Right: [f64; 4]) -> [f64; 4] {
    let [Ax, Ay, Az, Aw] = Left;
    let [Bx, By, Bz, Bw] = Right;
    [Aw * Bx + Ax * Bw + Ay * Bz - Az * By, Aw * By - Ax * Bz + Ay * Bw + Az * Bx, Aw * Bz + Ax * By - Ay * Bx + Az * Bw, Aw * Bw - Ax * Bx - Ay * By - Az * Bz]
}

fn rotate(Turn: [f64; 4], Point: [f64; 3]) -> [f64; 3] {
    let [X, Y, Z, W] = Turn;
    let T = [2.0 * (Y * Point[2] - Z * Point[1]), 2.0 * (Z * Point[0] - X * Point[2]), 2.0 * (X * Point[1] - Y * Point[0])];
    [Point[0] + W * T[0] + (Y * T[2] - Z * T[1]), Point[1] + W * T[1] + (Z * T[0] - X * T[2]), Point[2] + W * T[2] + (X * T[1] - Y * T[0])]
}

impl Pose {
    pub const Identity: Pose = Pose { Rotation: [0.0, 0.0, 0.0, 1.0], Translation: [0.0; 3], Scale: [1.0; 3] };

    pub fn at(Translation: [f64; 3]) -> Pose {
        Pose { Translation, ..Pose::Identity }
    }

    pub fn scaled(mut self, Scale: [f64; 3]) -> Pose {
        self.Scale = Scale;
        self
    }

    pub fn then(self, Parent: Pose) -> Pose {
        let Scaled = [self.Translation[0] * Parent.Scale[0], self.Translation[1] * Parent.Scale[1], self.Translation[2] * Parent.Scale[2]];
        let Moved = rotate(Parent.Rotation, Scaled);
        Pose {
            Rotation: multiply(Parent.Rotation, self.Rotation),
            Translation: [Moved[0] + Parent.Translation[0], Moved[1] + Parent.Translation[1], Moved[2] + Parent.Translation[2]],
            Scale: [self.Scale[0] * Parent.Scale[0], self.Scale[1] * Parent.Scale[1], self.Scale[2] * Parent.Scale[2]],
        }
    }

    pub fn inverse(self) -> Pose {
        let Turn = [-self.Rotation[0], -self.Rotation[1], -self.Rotation[2], self.Rotation[3]];
        let Scale = self.Scale.map(|Axis| if Axis.abs() < 1e-8 { 0.0 } else { 1.0 / Axis });
        let Back = rotate(Turn, [-self.Translation[0] * Scale[0], -self.Translation[1] * Scale[1], -self.Translation[2] * Scale[2]]);
        Pose { Rotation: Turn, Translation: Back, Scale }
    }

    pub fn read(Found: &Value) -> Option<Pose> {
        Some(Pose { Rotation: Found.get::<[f64; 4]>("Rotation")?, Translation: Found.get::<[f64; 3]>("Translation")?, Scale: Found.get::<[f64; 3]>("Scale3D")? })
    }

    pub fn write(self, Target: &mut Value) {
        Target.set::<[f64; 4]>("Rotation", self.Rotation);
        Target.set::<[f64; 3]>("Translation", self.Translation);
        Target.set::<[f64; 3]>("Scale3D", self.Scale);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bone {
    pub Name: String,
    pub Parent: Option<String>,
    pub Rest: Pose,
}

fn boneCount(Body: Object) -> i32 {
    Body.call("GetNumBones", |_| {}).and_then(|mut Result| Result.get::<i32>("ReturnValue")).unwrap_or(0)
}

fn boneName(Body: Object, Index: i32) -> Option<String> {
    Body.call("GetBoneName", |Arguments| {
        Arguments.set::<i32>("BoneIndex", Index);
    })?
    .getName("ReturnValue")
    .filter(|Name| !Name.is_empty() && Name != "None")
}

fn parentOf(Body: Object, Name: &str) -> Option<String> {
    Body.call("GetParentBone", |Arguments| {
        Arguments.setName("BoneName", Name);
    })?
    .getName("ReturnValue")
    .filter(|Found| !Found.is_empty() && Found != "None")
}

fn localRest(Body: Object, Index: i32) -> Option<Pose> {
    let mut Result = Body.call("GetRefPoseTransform", |Arguments| {
        Arguments.set::<i32>("BoneIndex", Index);
    })?;
    Pose::read(&Result.value("ReturnValue")?)
}

pub fn skeleton(Body: Object) -> Vec<Bone> {
    let mut Bones: Vec<Bone> = Vec::new();
    for Index in 0..boneCount(Body) {
        let Some(Name) = boneName(Body, Index) else { continue };
        let Local = localRest(Body, Index).unwrap_or(Pose::Identity);
        let Parent = parentOf(Body, &Name);
        let Above = Parent.as_ref().and_then(|Wanted| Bones.iter().find(|Known| &Known.Name == Wanted)).map(|Known| Known.Rest);
        Bones.push(Bone { Rest: Above.map(|Pose| Local.then(Pose)).unwrap_or(Local), Name, Parent });
    }
    Bones
}

pub fn hasBone(Body: Object, Name: &str) -> bool {
    Body.call("GetBoneIndex", |Arguments| {
        Arguments.setName("BoneName", Name);
    })
    .and_then(|mut Result| Result.get::<i32>("ReturnValue"))
    .is_some_and(|Index| Index >= 0)
}

pub fn rest(Body: Object, Name: &str) -> Option<Pose> {
    skeleton(Body).into_iter().find(|Found| Found.Name.eq_ignore_ascii_case(Name)).map(|Found| Found.Rest)
}

pub fn rootBone(Body: Object) -> Option<String> {
    boneName(Body, 0)
}

pub fn attach(Owner: Object, Body: Object, Mesh: Object, Bone: &str, Placement: Pose, HideFromOwner: bool) -> Option<Object> {
    let Rest = rest(Body, Bone)?;
    attachRelative(Owner, Body, Mesh, Bone, Placement.then(Rest.inverse()), HideFromOwner)
}

pub fn attachRelative(Owner: Object, Body: Object, Mesh: Object, Bone: &str, Relative: Pose, HideFromOwner: bool) -> Option<Object> {
    let Class = Object::find(MeshComponentClass)?;
    let Part = Owner
        .call("AddComponentByClass", |Arguments| {
            Arguments.setObject("Class", Class);
            Arguments.setBool("bManualAttachment", true);
            if let Some(mut Relative) = Arguments.value("RelativeTransform") {
                Pose::Identity.write(&mut Relative);
            }
            Arguments.setBool("bDeferredFinish", false);
        })?
        .getObject("ReturnValue")?;
    crate::world::setMobility(Part, Movable);
    crate::world::setMeshObject(Part, Mesh);
    Part.call("SetCollisionEnabled", |Arguments| {
        Arguments.set::<u8>("NewType", NoCollision);
    });
    if HideFromOwner {
        Part.call("SetOwnerNoSee", |Arguments| {
            Arguments.setBool("bNewOwnerNoSee", true);
        });
    }
    Part.call("K2_AttachToComponent", |Arguments| {
        Arguments.setObject("Parent", Body);
        Arguments.setName("SocketName", Bone);
        Arguments.set::<u8>("LocationRule", SnapToTarget);
        Arguments.set::<u8>("RotationRule", SnapToTarget);
        Arguments.set::<u8>("ScaleRule", KeepRelative);
        Arguments.setBool("bWeldSimulatedBodies", false);
    });
    Part.call("K2_SetRelativeTransform", |Arguments| {
        if let Some(mut Target) = Arguments.value("NewTransform") {
            Relative.write(&mut Target);
        }
        Arguments.setBool("bSweep", false);
        Arguments.setBool("bTeleport", true);
    });
    Some(Part)
}

pub fn remove(Part: Object) -> bool {
    Part.call("K2_DestroyComponent", |Arguments| {
        Arguments.setObject("Object", Part);
    })
    .is_some()
}

pub fn skeletalMeshes(Owner: Object) -> Vec<Object> {
    crate::render::components(Owner, SkeletalComponentClass)
}

pub fn hideSkin(Owner: Object, Hidden: bool) -> usize {
    skeletalMeshes(Owner)
        .into_iter()
        .filter(|Skin| {
            Skin.call("SetHiddenInGame", |Arguments| {
                Arguments.setBool("NewHidden", Hidden);
                Arguments.setBool("bPropagateToChildren", false);
            })
            .is_some()
        })
        .count()
}

pub fn skeletonObj(Body: Object) -> String {
    let Corners: [[f64; 3]; 8] = [[-1.0, -1.0, -1.0], [1.0, -1.0, -1.0], [1.0, 1.0, -1.0], [-1.0, 1.0, -1.0], [-1.0, -1.0, 1.0], [1.0, -1.0, 1.0], [1.0, 1.0, 1.0], [-1.0, 1.0, 1.0]];
    let Faces: [[usize; 4]; 6] = [[1, 4, 3, 2], [5, 6, 7, 8], [1, 2, 6, 5], [2, 3, 7, 6], [3, 4, 8, 7], [4, 1, 5, 8]];
    let mut Text = String::from("# SCIENCE! skeleton: one 2 cm cube per bone at its rest position, grouped by bone name, Y up (OBJ), centimetres\n");
    let mut Base = 0;
    for Found in skeleton(Body) {
        Text.push_str(&format!("o {}\n", Found.Name));
        let [X, Y, Z] = Found.Rest.Translation;
        for Corner in Corners {
            Text.push_str(&format!("v {:.3} {:.3} {:.3}\n", X + Corner[0], Z + Corner[1], Y + Corner[2]));
        }
        for Face in Faces {
            Text.push_str(&format!("f {} {} {} {}\n", Base + Face[0], Base + Face[1], Base + Face[2], Base + Face[3]));
        }
        Base += 8;
    }
    Text
}

const DecalMaster: &str = "/Game/Textures/M_AbioticDecal_Master.M_AbioticDecal_Master";

pub fn decalMaterial(Image: &str) -> Option<Object> {
    let Some(Master) = crate::render::Material::find(DecalMaster) else {
        crate::warn("bodies: the game's decal material was not found");
        return None;
    };
    let Instance = Master.instance()?;
    Instance.texture("Texture", crate::render::Texture::Mod(Image));
    Some(Instance.object())
}

const DecalClass: &str = "/Script/Engine.DecalComponent";

pub fn decal(Owner: Object, Body: Object, Material: Object, Bone: &str, Placement: Pose, Size: [f64; 3]) -> Option<Object> {
    let Rest = rest(Body, Bone)?;
    let Class = Object::find(DecalClass)?;
    let Made = Owner
        .call("AddComponentByClass", |Arguments| {
            Arguments.setObject("Class", Class);
            Arguments.setBool("bManualAttachment", true);
            if let Some(mut Relative) = Arguments.value("RelativeTransform") {
                Pose::Identity.write(&mut Relative);
            }
            Arguments.setBool("bDeferredFinish", false);
        })
        .and_then(|mut Result| Result.getObject("ReturnValue"));
    let Some(Made) = Made else {
        crate::warn(&format!("bodies: the decal could not be made on {Bone}"));
        return None;
    };
    Made.set::<[f64; 3]>("DecalSize", Size);
    Made.call("SetDecalMaterial", |Arguments| {
        Arguments.setObject("NewDecalMaterial", Material);
    });
    Made.call("K2_AttachToComponent", |Arguments| {
        Arguments.setObject("Parent", Body);
        Arguments.setName("SocketName", Bone);
        Arguments.set::<u8>("LocationRule", SnapToTarget);
        Arguments.set::<u8>("RotationRule", SnapToTarget);
        Arguments.set::<u8>("ScaleRule", KeepRelative);
        Arguments.setBool("bWeldSimulatedBodies", false);
    });
    let Relative = Placement.then(Rest.inverse());
    Made.call("K2_SetRelativeTransform", |Arguments| {
        if let Some(mut Target) = Arguments.value("NewTransform") {
            Pose { Scale: [1.0; 3], ..Relative }.write(&mut Target);
        }
        Arguments.setBool("bSweep", false);
        Arguments.setBool("bTeleport", true);
    });
    Made.call("MarkRenderStateDirty", |_| {});
    for Skin in skeletalMeshes(Owner) {
        Skin.call("SetReceivesDecals", |Arguments| {
            Arguments.setBool("bNewReceivesDecals", true);
        });
    }
    Some(Made)
}

pub fn turn(Pitch: f64, Yaw: f64, Roll: f64) -> [f64; 4] {
    crate::world::Transform::at([0.0; 3]).rotated(Pitch, Yaw, Roll).quaternion()
}
