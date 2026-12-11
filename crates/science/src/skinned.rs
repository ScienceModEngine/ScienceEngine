use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::engine::{Object, runOnGameThread};
use crate::world::{self, Actor, Transform};

const Magic: &[u8; 8] = b"SCISKIN1";
const MeshClass: &str = "/Script/ProceduralMeshComponent.ProceduralMeshComponent";
const HolderClass: &str = "/Script/Engine.Actor";
const FrameGap: Duration = Duration::from_millis(16);
const Centimetres: f32 = 100.0;

type Matrix = [f32; 16];

struct SkinVertex {
    Position: [f32; 3],
    Normal: [f32; 3],
    Uv: [f32; 2],
    Joints: [u16; 4],
    Weights: [f32; 4],
}

struct SkinBone {
    Name: String,
    Parent: i32,
    Translation: [f32; 3],
    Rotation: [f32; 4],
    Scale: [f32; 3],
    InverseBind: Matrix,
}

struct Track {
    Bone: usize,
    Path: u8,
    Step: bool,
    Times: Vec<f32>,
    Values: Vec<f32>,
}

struct Clip {
    Name: String,
    Duration: f32,
    Tracks: Vec<Track>,
}

pub struct SkinnedModel {
    Vertices: Vec<SkinVertex>,
    Indices: Vec<u32>,
    Bones: Vec<SkinBone>,
    Clips: Vec<Clip>,
}

struct Reader<'a> {
    Bytes: &'a [u8],
    At: usize,
}

impl Reader<'_> {
    fn take(&mut self, Count: usize) -> Option<&[u8]> {
        let Found = self.Bytes.get(self.At..self.At + Count)?;
        self.At += Count;
        Some(Found)
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn i32(&mut self) -> Option<i32> {
        Some(i32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }

    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    fn f32(&mut self) -> Option<f32> {
        Some(f32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn floats<const N: usize>(&mut self) -> Option<[f32; N]> {
        let mut Out = [0.0; N];
        for Slot in Out.iter_mut() {
            *Slot = self.f32()?;
        }
        Some(Out)
    }

    fn name(&mut self) -> Option<String> {
        let Length = self.u16()? as usize;
        Some(String::from_utf8_lossy(self.take(Length)?).into_owned())
    }
}

fn parse(Bytes: &[u8]) -> Option<SkinnedModel> {
    if !Bytes.starts_with(Magic) {
        return None;
    }
    let mut Read = Reader { Bytes, At: Magic.len() };
    let (VertexCount, IndexCount, BoneCount, ClipCount) = (Read.u32()? as usize, Read.u32()? as usize, Read.u32()? as usize, Read.u32()? as usize);
    let mut Vertices = Vec::with_capacity(VertexCount);
    for _ in 0..VertexCount {
        let Position = Read.floats::<3>()?;
        let Normal = Read.floats::<3>()?;
        let Uv = Read.floats::<2>()?;
        let Joints = [Read.u16()?, Read.u16()?, Read.u16()?, Read.u16()?];
        let Weights = Read.floats::<4>()?;
        Vertices.push(SkinVertex { Position, Normal, Uv, Joints, Weights });
    }
    let mut Indices = Vec::with_capacity(IndexCount);
    for _ in 0..IndexCount {
        Indices.push(Read.u32()?);
    }
    let mut Bones = Vec::with_capacity(BoneCount);
    for _ in 0..BoneCount {
        Bones.push(SkinBone { Name: Read.name()?, Parent: Read.i32()?, Translation: Read.floats::<3>()?, Rotation: Read.floats::<4>()?, Scale: Read.floats::<3>()?, InverseBind: Read.floats::<16>()? });
    }
    let mut Clips = Vec::with_capacity(ClipCount);
    for _ in 0..ClipCount {
        let Name = Read.name()?;
        let Duration = Read.f32()?;
        let TrackCount = Read.u32()? as usize;
        let mut Tracks = Vec::with_capacity(TrackCount);
        for _ in 0..TrackCount {
            let Bone = Read.u32()? as usize;
            let Path = Read.u8()?;
            let Step = Read.u8()? != 0;
            let Keys = Read.u32()? as usize;
            let Times: Vec<f32> = (0..Keys).map(|_| Read.f32()).collect::<Option<_>>()?;
            let Width = if Path == 1 { 4 } else { 3 };
            let Values: Vec<f32> = (0..Keys * Width).map(|_| Read.f32()).collect::<Option<_>>()?;
            Tracks.push(Track { Bone, Path, Step, Times, Values });
        }
        Clips.push(Clip { Name, Duration, Tracks });
    }
    Some(SkinnedModel { Vertices, Indices, Bones, Clips })
}

static Models: Mutex<Vec<(String, Arc<SkinnedModel>)>> = Mutex::new(Vec::new());

pub fn load(Path: &str) -> Option<Arc<SkinnedModel>> {
    if let Some(Found) = Models.lock().ok()?.iter().find(|(Known, _)| Known == Path).map(|(_, Model)| Model.clone()) {
        return Some(Found);
    }
    let Bytes = crate::assetBytes(Path)?;
    let Some(Made) = parse(&Bytes) else {
        crate::warn(&format!("skinned: {Path} is not a compiled animated model (build the mod with Sciencify)"));
        return None;
    };
    let Made = Arc::new(Made);
    crate::info(&format!("skinned: {Path} has {} vertices, {} bones, clips {:?}", Made.Vertices.len(), Made.Bones.len(), Made.Clips.iter().map(|Found| Found.Name.as_str()).collect::<Vec<_>>()));
    if let Ok(mut List) = Models.lock() {
        List.push((Path.to_string(), Made.clone()));
    }
    Some(Made)
}

impl SkinnedModel {
    pub fn clips(&self) -> Vec<String> {
        self.Clips.iter().map(|Found| Found.Name.clone()).collect()
    }

    pub fn bones(&self) -> Vec<String> {
        self.Bones.iter().map(|Found| Found.Name.clone()).collect()
    }

    pub fn clipLength(&self, Name: &str) -> Option<f32> {
        self.Clips.iter().find(|Found| Found.Name.eq_ignore_ascii_case(Name)).map(|Found| Found.Duration)
    }
}

fn fromTrs(T: [f32; 3], R: [f32; 4], S: [f32; 3]) -> Matrix {
    let [X, Y, Z, W] = R;
    let (Xx, Yy, Zz, Xy, Xz, Yz, Wx, Wy, Wz) = (X * X, Y * Y, Z * Z, X * Y, X * Z, Y * Z, W * X, W * Y, W * Z);
    [
        (1.0 - 2.0 * (Yy + Zz)) * S[0],
        (2.0 * (Xy + Wz)) * S[0],
        (2.0 * (Xz - Wy)) * S[0],
        0.0,
        (2.0 * (Xy - Wz)) * S[1],
        (1.0 - 2.0 * (Xx + Zz)) * S[1],
        (2.0 * (Yz + Wx)) * S[1],
        0.0,
        (2.0 * (Xz + Wy)) * S[2],
        (2.0 * (Yz - Wx)) * S[2],
        (1.0 - 2.0 * (Xx + Yy)) * S[2],
        0.0,
        T[0],
        T[1],
        T[2],
        1.0,
    ]
}

fn multiply(A: &Matrix, B: &Matrix) -> Matrix {
    let mut Out = [0.0; 16];
    for Column in 0..4 {
        for Row in 0..4 {
            Out[Column * 4 + Row] = (0..4).map(|K| A[K * 4 + Row] * B[Column * 4 + K]).sum();
        }
    }
    Out
}

fn point(M: &Matrix, P: [f32; 3]) -> [f32; 3] {
    [M[0] * P[0] + M[4] * P[1] + M[8] * P[2] + M[12], M[1] * P[0] + M[5] * P[1] + M[9] * P[2] + M[13], M[2] * P[0] + M[6] * P[1] + M[10] * P[2] + M[14]]
}

fn direction(M: &Matrix, P: [f32; 3]) -> [f32; 3] {
    [M[0] * P[0] + M[4] * P[1] + M[8] * P[2], M[1] * P[0] + M[5] * P[1] + M[9] * P[2], M[2] * P[0] + M[6] * P[1] + M[10] * P[2]]
}

fn nlerp(A: [f32; 4], B: [f32; 4], T: f32) -> [f32; 4] {
    let Sign = if A.iter().zip(B.iter()).map(|(X, Y)| X * Y).sum::<f32>() < 0.0 { -1.0 } else { 1.0 };
    let Mixed = [0, 1, 2, 3].map(|I| A[I] * (1.0 - T) + B[I] * Sign * T);
    let Length = Mixed.iter().map(|V| V * V).sum::<f32>().sqrt().max(1e-8);
    Mixed.map(|V| V / Length)
}

fn sample(Found: &Track, Time: f32) -> Vec<f32> {
    let Width = if Found.Path == 1 { 4 } else { 3 };
    let at = |Key: usize| Found.Values[Key * Width..Key * Width + Width].to_vec();
    let Last = Found.Times.len().saturating_sub(1);
    if Found.Times.is_empty() {
        return Vec::new();
    }
    if Time <= Found.Times[0] {
        return at(0);
    }
    if Time >= Found.Times[Last] {
        return at(Last);
    }
    let Key = Found.Times.iter().rposition(|Start| *Start <= Time).unwrap_or(0).min(Last.saturating_sub(1));
    if Found.Step {
        return at(Key);
    }
    let Span = (Found.Times[Key + 1] - Found.Times[Key]).max(1e-6);
    let T = (Time - Found.Times[Key]) / Span;
    let (A, B) = (at(Key), at(Key + 1));
    if Width == 4 {
        nlerp([A[0], A[1], A[2], A[3]], [B[0], B[1], B[2], B[3]], T).to_vec()
    } else {
        A.iter().zip(B.iter()).map(|(X, Y)| X + (Y - X) * T).collect()
    }
}

fn pose(Model: &SkinnedModel, Playing: Option<(usize, f32)>) -> Vec<Matrix> {
    let mut Local: Vec<([f32; 3], [f32; 4], [f32; 3])> = Model.Bones.iter().map(|Found| (Found.Translation, Found.Rotation, Found.Scale)).collect();
    if let Some((Index, Time)) = Playing
        && let Some(Found) = Model.Clips.get(Index)
    {
        for Item in &Found.Tracks {
            let Value = sample(Item, Time);
            let Some(Slot) = Local.get_mut(Item.Bone) else { continue };
            match (Item.Path, Value.len()) {
                (0, 3) => Slot.0 = [Value[0], Value[1], Value[2]],
                (1, 4) => Slot.1 = [Value[0], Value[1], Value[2], Value[3]],
                (2, 3) => Slot.2 = [Value[0], Value[1], Value[2]],
                _ => {}
            }
        }
    }
    let mut Global: Vec<Matrix> = Vec::with_capacity(Local.len());
    for (Index, (T, R, S)) in Local.iter().enumerate() {
        let Own = fromTrs(*T, *R, *S);
        let Parent = Model.Bones[Index].Parent;
        let Placed = if Parent >= 0 && (Parent as usize) < Global.len() { multiply(&Global[Parent as usize], &Own) } else { Own };
        Global.push(Placed);
    }
    Global.iter().zip(Model.Bones.iter()).map(|(Placed, Found)| multiply(Placed, &Found.InverseBind)).collect()
}

fn toUnreal(P: [f32; 3], Scale: f32) -> [f64; 3] {
    [(P[2] * Scale) as f64, (-P[0] * Scale) as f64, (P[1] * Scale) as f64]
}

fn skin(Model: &SkinnedModel, Joints: &[Matrix], Scale: f32) -> (Vec<[f64; 3]>, Vec<[f64; 3]>) {
    let mut Positions = Vec::with_capacity(Model.Vertices.len());
    let mut Normals = Vec::with_capacity(Model.Vertices.len());
    for Found in &Model.Vertices {
        let mut P = [0.0f32; 3];
        let mut N = [0.0f32; 3];
        for Slot in 0..4 {
            let Weight = Found.Weights[Slot];
            if Weight <= 0.0 {
                continue;
            }
            let Some(M) = Joints.get(Found.Joints[Slot] as usize) else { continue };
            let (Moved, Turned) = (point(M, Found.Position), direction(M, Found.Normal));
            for Axis in 0..3 {
                P[Axis] += Moved[Axis] * Weight;
                N[Axis] += Turned[Axis] * Weight;
            }
        }
        let Length = (N[0] * N[0] + N[1] * N[1] + N[2] * N[2]).sqrt().max(1e-8);
        Positions.push(toUnreal(P, Scale * Centimetres));
        Normals.push(toUnreal([N[0] / Length, N[1] / Length, N[2] / Length], 1.0));
    }
    (Positions, Normals)
}

struct Live {
    Holder: Actor,
    Path: String,
    Mesh: Object,
    Owned: bool,
    Model: Arc<SkinnedModel>,
    Clip: Option<usize>,
    Looping: bool,
    Speed: f32,
    Started: Instant,
    Scale: f32,
}

static Lives: Mutex<Vec<Live>> = Mutex::new(Vec::new());
static Ticking: AtomicBool = AtomicBool::new(false);
static TickQueued: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Animated {
    pub Holder: Actor,
    pub Mesh: Object,
}

fn upload(Mesh: Object, Positions: &[[f64; 3]], Normals: &[[f64; 3]], Model: &SkinnedModel, Create: bool) -> bool {
    Mesh.call(if Create { "CreateMeshSection" } else { "UpdateMeshSection" }, |Arguments| {
        Arguments.set::<i32>("SectionIndex", 0);
        if let Some(mut List) = Arguments.list("Vertices")
            && List.resize(Positions.len())
        {
            for (Index, Value) in Positions.iter().enumerate() {
                List.set::<[f64; 3]>(Index, *Value);
            }
        }
        if let Some(mut List) = Arguments.list("Normals")
            && List.resize(Normals.len())
        {
            for (Index, Value) in Normals.iter().enumerate() {
                List.set::<[f64; 3]>(Index, *Value);
            }
        }
        if let Some(mut List) = Arguments.list("UV0")
            && List.resize(Model.Vertices.len())
        {
            for (Index, Found) in Model.Vertices.iter().enumerate() {
                List.set::<[f64; 2]>(Index, [Found.Uv[0] as f64, Found.Uv[1] as f64]);
            }
        }
        if Create {
            if let Some(mut List) = Arguments.list("Triangles")
                && List.resize(Model.Indices.len())
            {
                for (Index, Value) in Model.Indices.iter().enumerate() {
                    List.set::<i32>(Index, *Value as i32);
                }
            }
            Arguments.setBool("bCreateCollision", false);
        }
    })
    .is_some()
}

fn tick() {
    let Work: Vec<(Object, Arc<SkinnedModel>, Option<(usize, f32)>, f32)> = {
        let Ok(mut List) = Lives.lock() else { return };
        List.retain(|Found| Object::find(&Found.Path) == Some(Found.Holder.object()) && Found.Mesh.outer() == Some(Found.Holder.object()));
        if List.is_empty() {
            Ticking.store(false, Ordering::Release);
        }
        List.iter()
            .filter(|Found| Found.Clip.is_some())
            .map(|Found| {
                let Playing = Found.Clip.and_then(|Index| {
                    let Length = Found.Model.Clips.get(Index)?.Duration.max(1e-3);
                    let Elapsed = Found.Started.elapsed().as_secs_f32() * Found.Speed;
                    Some((Index, if Found.Looping { Elapsed.rem_euclid(Length) } else { Elapsed.min(Length) }))
                });
                (Found.Mesh, Found.Model.clone(), Playing, Found.Scale)
            })
            .collect()
    };
    for (Mesh, Model, Playing, Scale) in Work {
        let Joints = pose(&Model, Playing);
        let (Positions, Normals) = skin(&Model, &Joints, Scale);
        upload(Mesh, &Positions, &Normals, &Model, false);
    }
}

fn startTicking() {
    if Ticking.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(|| {
        while Ticking.load(Ordering::Acquire) {
            std::thread::sleep(FrameGap);
            if !TickQueued.swap(true, Ordering::AcqRel) {
                runOnGameThread(|| {
                    tick();
                    TickQueued.store(false, Ordering::Release);
                });
            }
        }
    });
}

fn build(Holder: Actor, Path: &str, Material: Option<Object>, Relative: Transform, Owned: bool) -> Option<Animated> {
    let Model = load(Path)?;
    let Class = Object::find(MeshClass).or_else(|| Object::load("/Script/CoreUObject.Class", MeshClass))?;
    let Mesh = Holder
        .object()
        .call("AddComponentByClass", |Arguments| {
            Arguments.setObject("Class", Class);
            Arguments.setBool("bManualAttachment", false);
            if let Some(mut Target) = Arguments.value("RelativeTransform") {
                Relative.write(&mut Target);
            }
            Arguments.setBool("bDeferredFinish", false);
        })?
        .getObject("ReturnValue")?;
    let Scale = 1.0f32;
    let Joints = pose(&Model, None);
    let (Positions, Normals) = skin(&Model, &Joints, Scale);
    if !upload(Mesh, &Positions, &Normals, &Model, true) {
        crate::warn(&format!("skinned: {Path} could not be built as a mesh"));
        if Owned {
            Holder.destroy();
        } else {
            Mesh.call("K2_DestroyComponent", |Arguments| {
                Arguments.setObject("Object", Mesh);
            });
        }
        return None;
    }
    if let Some(Look) = Material {
        world::setMaterial(Mesh, 0, Look);
    }
    if let Ok(mut List) = Lives.lock() {
        List.push(Live { Holder, Path: Holder.object().path(), Mesh, Owned, Model, Clip: None, Looping: true, Speed: 1.0, Started: Instant::now(), Scale });
    }
    startTicking();
    Some(Animated { Holder, Mesh })
}

pub fn spawn(Path: &str, Place: Transform, Material: Option<Object>) -> Option<Animated> {
    let Holder = world::spawn(HolderClass, Place)?;
    let Made = build(Holder, Path, Material, Transform::at([0.0; 3]), true)?;
    Holder.object().call("K2_SetActorTransform", |Arguments| {
        if let Some(mut Target) = Arguments.value("NewTransform") {
            Place.write(&mut Target);
        }
        Arguments.setBool("bSweep", false);
        Arguments.setBool("bTeleport", true);
    });
    Some(Made)
}

pub fn attach(Owner: Actor, Path: &str, Material: Option<Object>, Placement: Transform) -> Option<Animated> {
    build(Owner, Path, Material, Placement, false)
}

pub fn on(Owner: Actor) -> Vec<Animated> {
    Lives.lock().map(|List| List.iter().filter(|Found| Found.Holder == Owner).map(|Found| Animated { Holder: Found.Holder, Mesh: Found.Mesh }).collect()).unwrap_or_default()
}

impl Animated {
    pub fn actor(self) -> Actor {
        self.Holder
    }

    pub fn setHidden(self, Hidden: bool) -> bool {
        self.Mesh
            .call("SetHiddenInGame", |Arguments| {
                Arguments.setBool("NewHidden", Hidden);
                Arguments.setBool("bPropagateToChildren", true);
            })
            .is_some()
    }

    pub fn play(self, Clip: &str, Looping: bool, Speed: f32) -> bool {
        let Ok(mut List) = Lives.lock() else { return false };
        let Some(Found) = List.iter_mut().find(|Found| Found.Mesh == self.Mesh) else { return false };
        let Some(Index) = Found.Model.Clips.iter().position(|Item| Item.Name.eq_ignore_ascii_case(Clip)) else {
            crate::warn(&format!("skinned: no clip {Clip}; the model has {:?}", Found.Model.clips()));
            return false;
        };
        Found.Clip = Some(Index);
        Found.Looping = Looping;
        Found.Speed = Speed;
        Found.Started = Instant::now();
        true
    }

    pub fn stop(self) -> bool {
        let Rested = {
            let Ok(mut List) = Lives.lock() else { return false };
            let Some(Found) = List.iter_mut().find(|Found| Found.Mesh == self.Mesh) else { return false };
            Found.Clip = None;
            (Found.Mesh, Found.Model.clone(), Found.Scale)
        };
        let (Mesh, Model, Scale) = Rested;
        let Joints = pose(&Model, None);
        let (Positions, Normals) = skin(&Model, &Joints, Scale);
        upload(Mesh, &Positions, &Normals, &Model, false)
    }

    pub fn setScale(self, Scale: f32) -> bool {
        let Ok(mut List) = Lives.lock() else { return false };
        let Some(Found) = List.iter_mut().find(|Found| Found.Mesh == self.Mesh) else { return false };
        Found.Scale = Scale;
        true
    }

    pub fn playing(self) -> Option<String> {
        let List = Lives.lock().ok()?;
        let Found = List.iter().find(|Found| Found.Mesh == self.Mesh)?;
        Found.Clip.and_then(|Index| Found.Model.Clips.get(Index)).map(|Item| Item.Name.clone())
    }

    pub fn mesh(self) -> Option<Object> {
        Some(self.Mesh)
    }

    pub fn destroy(self) -> bool {
        let Owned = Lives.lock().ok().and_then(|mut List| {
            let Index = List.iter().position(|Found| Found.Mesh == self.Mesh)?;
            Some(List.remove(Index).Owned)
        });
        match Owned {
            Some(false) => self
                .Mesh
                .call("K2_DestroyComponent", |Arguments| {
                    Arguments.setObject("Object", self.Mesh);
                })
                .is_some(),
            _ => self.Holder.destroy(),
        }
    }
}
