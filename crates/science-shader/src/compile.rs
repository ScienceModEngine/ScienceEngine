use std::collections::HashMap;
use std::ffi::{CString, c_void};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use science_log::{debug as writeDebug, warn as writeWarn};
use windows::Win32::Graphics::Direct3D::ID3DBlob;
use windows::core::Interface;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryW(Name: *const u16) -> *mut c_void;
    fn GetProcAddress(Module: *mut c_void, Name: *const u8) -> *mut c_void;
}

type CompileFn = unsafe extern "system" fn(*const c_void, usize, *const u8, *const c_void, *const c_void, *const u8, *const u8, u32, u32, *mut *mut c_void, *mut *mut c_void) -> i32;

const OptimizationLevel3: u32 = 1 << 15;
const PixelTarget: &str = "ps_5_0";
const VertexTarget: &str = "vs_5_0";

pub const Prelude: &str = "cbuffer ScienceConstants : register(b0) { float2 Screen; float2 Size; float Time; float Opacity; float2 Mouse; float2 View; float2 ScienceSpare; float4 Params[8]; }; Texture2D Image0 : register(t0); Texture2D Image1 : register(t1); Texture2D Image2 : register(t2); Texture2D Image3 : register(t3); Texture2D Scene : register(t4); SamplerState Smooth : register(s0); SamplerState Sharp : register(s1); float2 ScreenUV(float2 UV) { return (Screen + UV * Size) / max(View, float2(1.0, 1.0)); } ";

const Wrapper: &str = "
float4 ScienceMain(float2 UV : TEXCOORD0) : SV_Target
{
    float4 ScienceColor = main(UV);
    return float4(ScienceColor.rgb, ScienceColor.a * Opacity);
}
";

const VertexSource: &str = "struct ScienceVertex
{
    float2 UV : TEXCOORD0;
    float4 Position : SV_Position;
};
ScienceVertex main(uint Id : SV_VertexID)
{
    ScienceVertex Out;
    Out.UV = float2(float((Id << 1) & 2), float(Id & 2));
    Out.Position = float4(Out.UV.x * 2.0 - 1.0, 1.0 - Out.UV.y * 2.0, 0.0, 1.0);
    return Out;
}
";

static Compiler: OnceLock<Option<CompileFn>> = OnceLock::new();
static Compiled: Mutex<Option<HashMap<String, Arc<Vec<u8>>>>> = Mutex::new(None);
static Vertex: OnceLock<Option<Arc<Vec<u8>>>> = OnceLock::new();

fn compiler() -> Option<CompileFn> {
    *Compiler.get_or_init(|| unsafe {
        let Name: Vec<u16> = "d3dcompiler_47.dll\0".encode_utf16().collect();
        let Module = LoadLibraryW(Name.as_ptr());
        if Module.is_null() {
            return None;
        }
        let Address = GetProcAddress(Module, c"D3DCompile".as_ptr() as *const u8);
        if Address.is_null() { None } else { Some(std::mem::transmute::<*mut c_void, CompileFn>(Address)) }
    })
}

pub fn blobBytes(Raw: *mut c_void) -> Vec<u8> {
    if Raw.is_null() {
        return Vec::new();
    }
    unsafe {
        let Blob = ID3DBlob::from_raw(Raw);
        let Size = Blob.GetBufferSize();
        let Data = Blob.GetBufferPointer() as *const u8;
        if Data.is_null() || Size == 0 { Vec::new() } else { std::slice::from_raw_parts(Data, Size).to_vec() }
    }
}

fn fingerprint(Parts: &[&str]) -> u64 {
    let mut Hash = 0xcbf2_9ce4_8422_2325u64;
    for Part in Parts {
        for Byte in Part.bytes().chain(std::iter::once(0)) {
            Hash ^= Byte as u64;
            Hash = Hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    Hash
}

fn cacheFile(Hash: u64) -> Option<PathBuf> {
    Some(science_log::logFolder()?.join("ShaderCache").join(format!("{Hash:016x}.cso")))
}

fn compileText(Source: &str, Name: &str, EntryName: &str, Target: &str) -> Result<Vec<u8>, String> {
    let Hash = fingerprint(&[EntryName, Target, Source]);
    if let Some(Bytes) = cacheFile(Hash).and_then(|File| std::fs::read(File).ok()).filter(|Bytes| !Bytes.is_empty()) {
        return Ok(Bytes);
    }
    let Compile = compiler().ok_or("the HLSL compiler (d3dcompiler_47.dll) is not available")?;
    let (Label, Entry, Profile) = (CString::new(Name).unwrap_or_default(), CString::new(EntryName).unwrap_or_default(), CString::new(Target).unwrap_or_default());
    let (mut Code, mut Errors): (*mut c_void, *mut c_void) = (std::ptr::null_mut(), std::ptr::null_mut());
    let Result = unsafe {
        Compile(
            Source.as_ptr() as *const c_void,
            Source.len(),
            Label.as_ptr() as *const u8,
            std::ptr::null(),
            std::ptr::null(),
            Entry.as_ptr() as *const u8,
            Profile.as_ptr() as *const u8,
            OptimizationLevel3,
            0,
            &mut Code,
            &mut Errors,
        )
    };
    let Messages = String::from_utf8_lossy(&blobBytes(Errors)).trim_end_matches('\0').trim().to_string();
    let Bytecode = blobBytes(Code);
    if Result < 0 || Bytecode.is_empty() {
        return Err(if Messages.is_empty() { format!("the compiler failed (error {:#x})", Result as u32) } else { Messages });
    }
    if !Messages.is_empty() {
        writeDebug(&format!("{Name}: {Messages}"));
    }
    if let Some(File) = cacheFile(Hash) {
        if let Some(Folder) = File.parent() {
            let _ = std::fs::create_dir_all(Folder);
        }
        let _ = std::fs::write(File, &Bytecode);
    }
    Ok(Bytecode)
}

pub fn register(Key: &str, Source: &str) -> Result<usize, String> {
    let Full = format!("{Prelude}{Source}\n{Wrapper}");
    let Bytecode = compileText(&Full, Key, "ScienceMain", PixelTarget)?;
    let Size = Bytecode.len();
    if let Ok(mut Guard) = Compiled.lock() {
        Guard.get_or_insert_with(HashMap::new).insert(Key.to_string(), Arc::new(Bytecode));
    }
    Ok(Size)
}

pub fn pixel(Key: &str) -> Option<Arc<Vec<u8>>> {
    Compiled.lock().ok()?.as_ref()?.get(Key).cloned()
}

pub fn vertex() -> Option<Arc<Vec<u8>>> {
    Vertex
        .get_or_init(|| match compileText(VertexSource, "SCIENCE! vertex shader", "main", VertexTarget) {
            Ok(Bytes) => Some(Arc::new(Bytes)),
            Err(Problem) => {
                writeWarn(&format!("shaders: the built-in vertex shader did not compile: {Problem}"));
                None
            }
        })
        .clone()
}

pub fn removeOwner(Prefix: &str) {
    if let Ok(mut Guard) = Compiled.lock()
        && let Some(Map) = Guard.as_mut()
    {
        Map.retain(|Key, _| !Key.starts_with(Prefix));
    }
}

pub fn available() -> bool {
    compiler().is_some()
}
