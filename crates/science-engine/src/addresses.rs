use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use science_log::debug as writeLog;

use crate::symbols::{SymbolWant, findPdbPublics, loadSymbols};

const fn need(Key: &'static str, Name: &'static str) -> SymbolWant {
    SymbolWant { Key, Prefix: Name, Exact: Name, Required: true }
}

const fn maybe(Key: &'static str, Name: &'static str) -> SymbolWant {
    SymbolWant { Key, Prefix: Name, Exact: Name, Required: false }
}

pub const Wanted: &[SymbolWant] = &[
    need("ProcessEvent", "?ProcessEvent@UObject@@UEAAXPEAVUFunction@@PEAX@Z"),
    maybe("ScriptFunction", "?ProcessLocalScriptFunction@@YAXPEAVUObject@@AEAUFFrame@@QEAX@Z"),
    maybe("OpenLevel", "?OpenLevel@UGameplayStatics@@SAXPEBVUObject@@VFName@@_NVFString@@@Z"),
    maybe("SandboxMerge", "?MergeLoadedSandboxSettingsWithDefault@USandboxOptionSubsystem@@SA?AV?$TMap@VFName@@VFString@@VFDefaultSetAllocator@@U?$TDefaultMapHashableKeyFuncs@VFName@@VFString@@$0A@@@@@AEBV2@AEAW4EModifiedRuleset@@@Z"),
    need("FNameToString", "?ToString@FName@@QEBAXAEAVFString@@@Z"),
    need("FNameFromString", "??0FName@@QEAA@PEB_WW4EFindName@@@Z"),
    need("FMemoryFree", "?Free@FMemory@@SAXPEAX@Z"),
    maybe("PostRender", "?PostRender@UGameViewportClient@@UEAAXPEAVUCanvas@@@Z"),
    maybe("SlateApplication", "?CurrentApplication@FSlateApplication@@0V?$TSharedPtr@VFSlateApplication@@$00@@A"),
    maybe("SlateKeyboardFocus", "?GetKeyboardFocusedWidget@FSlateApplication@@UEBA?AV?$TSharedPtr@VSWidget@@$00@@XZ"),
    maybe("SlateWidgetType", "?GetType@SWidget@@QEBA?AVFName@@XZ"),
    maybe("CanvasDrawText", "?DrawText@UCanvas@@QEAAMPEBVUFont@@AEBVFString@@MMMMAEBUFFontRenderInfo@@@Z"),
    maybe("CanvasTextSize", "?TextSize@UCanvas@@QEAAXPEBVUFont@@AEBVFString@@AEAM2MM@Z"),
    maybe("CanvasDrawTile", "?DrawTile@FCanvas@@QEAAXNNNNMMMMAEBUFLinearColor@@PEBVFTexture@@_N@Z"),
    maybe("SmallFont", "?GetSmallFont@UEngine@@SAPEAVUFont@@XZ"),
    maybe("MediumFont", "?GetMediumFont@UEngine@@SAPEAVUFont@@XZ"),
    maybe("FontClass", "?GetPrivateStaticClass@UFont@@CAPEAVUClass@@XZ"),
    maybe("IsInGameThread", "?IsInGameThread@@YA_NXZ"),
    maybe("MemoryRealloc", "?Realloc@FMemory@@SAPEAXPEAX_KI@Z"),
    maybe("TextFromString", "?FromString@FText@@SA?AV1@AEBVFString@@@Z"),
    maybe("InitializeStruct", "?InitializeStruct@UScriptStruct@@UEBAXPEAXH@Z"),
    maybe("CopyScriptStruct", "?CopyScriptStruct@UScriptStruct@@QEBAXPEAXPEBXH@Z"),
    maybe("ScriptStructClass", "?GetPrivateStaticClass@UScriptStruct@@CAPEAVUClass@@XZ"),
    maybe("DataTableClass", "?GetPrivateStaticClass@UDataTable@@CAPEAVUClass@@XZ"),
    maybe("DataTableAddRow", "?AddRow@UDataTable@@UEAAXVFName@@AEBUFTableRowBase@@@Z"),
    maybe("DataTableRowNames", "?GetRowNames@UDataTable@@QEBA?AV?$TArray@VFName@@V?$TSizedDefaultAllocator@$0CA@@@@@XZ"),
    maybe("TextToString", "?ToString@FText@@QEBAAEBVFString@@XZ"),
    maybe("DataTableFindRow", "?FindRowUnchecked@UDataTable@@QEBAPEAEVFName@@@Z"),
    maybe("DataTableRemoveRow", "?RemoveRow@UDataTable@@UEAAXVFName@@@Z"),
    maybe("CompositeRefresh", "?UpdateCachedRowMap@UCompositeDataTable@@IEAAX_N@Z"),
    maybe("CompositeTableClass", "?GetPrivateStaticClass@UCompositeDataTable@@CAPEAVUClass@@XZ"),
    maybe("InputSettingsClass", "?GetPrivateStaticClass@UInputSettings@@CAPEAVUClass@@XZ"),
    maybe("GetPlayerController", "?GetPlayerController@UGameplayStatics@@SAPEAVAPlayerController@@PEBVUObject@@H@Z"),
    maybe("InputMappingManagerGet", "?Get@UInputMappingManager@@SAPEAV1@XZ"),
    maybe("GetPlayerActionMapping", "?GetPlayerActionMapping@UInputMappingManager@@QEBA?AUFInputActionKeyMapping@@PEAVAPlayerController@@VFName@@HUFGameplayTag@@_N@Z"),
    maybe("FindFunctionByName", "?FindFunctionByName@UClass@@QEBAPEAVUFunction@@VFName@@W4Type@EIncludeSuperFlag@@@Z"),
    maybe("StructInitialize", "?InitializeStruct@UStruct@@UEBAXPEAXH@Z"),
    maybe("StructDestroy", "?DestroyStruct@UStruct@@UEBAXPEAXH@Z"),
    maybe("MemoryMalloc", "?Malloc@FMemory@@SAPEAX_KI@Z"),
    maybe("ObjectClass", "?GetPrivateStaticClass@UObject@@CAPEAVUClass@@XZ"),
    maybe("ClassClass", "?GetPrivateStaticClass@UClass@@CAPEAV1@XZ"),
    maybe("MovieSetupFromIni", "?SetupLoadingScreenFromIni@FDefaultGameMoviePlayer@@UEAAXXZ"),
    maybe("EngineLoopInit", "?Init@FEngineLoop@@UEAAHXZ"),
    maybe("EngineTick", "?Tick@UGameEngine@@UEAAXM_N@Z"),
    maybe("GWorld", "?GWorld@@3VUWorldProxy@@A"),
    maybe("GEngine", "?GEngine@@3PEAVUEngine@@EA"),
    maybe("NetConnectionClass", "?GetPrivateStaticClass@UNetConnection@@CAPEAVUClass@@XZ"),
    maybe("AbioticLoginOptions", "?GetGameLoginOptions@UAbioticLocalPlayer@@UEBA?AVFString@@XZ"),
    maybe("LoginOptions", "?GetGameLoginOptions@ULocalPlayer@@UEBA?AVFString@@XZ"),
    maybe("AbioticApproveLogin", "?ApproveLogin@AAbioticGameSession@@EEAA?AVFString@@AEBV2@AEBUFUniqueNetIdRepl@@@Z"),
    maybe("ApproveLogin", "?ApproveLogin@AGameSession@@UEAA?AVFString@@AEBV2@AEBUFUniqueNetIdRepl@@@Z"),
    maybe("NetworkFailure", "?HandleNetworkFailure@UEngine@@UEAAXPEAVUWorld@@PEAVUNetDriver@@W4Type@ENetworkFailure@@AEBVFString@@@Z"),
    maybe("TravelFailure", "?HandleTravelFailure@UEngine@@UEAAXPEAVUWorld@@W4Type@ETravelFailure@@AEBVFString@@@Z"),
    maybe("ControlReceivedBunch", "?ReceivedBunch@UControlChannel@@UEAAXAEAVFInBunch@@@Z"),
    maybe("ControlMessageNames", "?Names@FNetControlMessageInfo@@0PAPEB_WA"),
    maybe("BitWriterSerialize", "?Serialize@FBitWriter@@UEAAXPEAX_J@Z"),
    maybe("ArchiveString", "??6@YAAEAVFArchive@@AEAV0@AEAVFString@@@Z"),
    maybe("ControlBunchNew", "??0FControlChannelOutBunch@@QEAA@PEAVUChannel@@_N@Z"),
    maybe("ControlBunchDelete", "??_GFControlChannelOutBunch@@UEAAPEAXI@Z"),
    maybe("ChannelSendBunch", "?SendBunch@UChannel@@UEAA?AUFPacketIdRange@@PEAVFOutBunch@@_N@Z"),
    maybe("PlayerSaveId", "?GetPlayerSaveID@UAbioticFunctionLibrary@@SA?AVFString@@PEBVAPlayerState@@@Z"),
    maybe("PlayerSaveGet", "?GetPlayerSave@UAbioticGameInstance@@QEAAPEAVUAbioticSave@@AEBVFString@@_N@Z"),
    maybe("KickPlayer", "?KickPlayer@AGameSession@@UEAA_NPEAVAPlayerController@@AEBVFText@@@Z"),
    maybe("WorldSavePath", "?GetWorldSaveFilePath@UAbioticFunctionLibrary@@SA?AVFString@@AEBV2@0_NH@Z"),
    maybe("GDynamicRHI", "?GDynamicRHI@@3PEAVFDynamicRHI@@EA"),
    maybe("D3D12RhiVtable", "??_7FD3D12DynamicRHI@@6B@"),
    maybe("RhiGetDevice", "?RHIGetDevice@FD3D12DynamicRHI@@UEBAPEAUID3D12Device@@I@Z"),
    maybe("RhiGetQueue", "?RHIGetCommandQueue@FD3D12DynamicRHI@@UEBAPEAUID3D12CommandQueue@@XZ"),
    maybe("RhiGetResource", "?RHIGetResource@FD3D12DynamicRHI@@UEBAPEAUID3D12Resource@@PEAVFRHITexture@@@Z"),
    maybe("KeepReferenced", "?RegisterReferencedObject@UGameInstance@@UEAAXPEAVUObject@@@Z"),
    maybe("DropReferenced", "?UnregisterReferencedObject@UGameInstance@@UEAAXPEAVUObject@@@Z"),
    maybe("TextureGetPlatformData", "?GetPlatformData@UTexture2D@@QEAAPEAUFTexturePlatformData@@XZ"),
    maybe("TextureSetPlatformData", "?SetPlatformData@UTexture2D@@QEAAXPEAUFTexturePlatformData@@@Z"),
    maybe("StreamingUnlink", "?UnlinkStreaming@UStreamableRenderAsset@@QEAAXXZ"),
    maybe("PostLoad", "?ConditionalPostLoad@UObject@@QEAAXXZ"),
    maybe("PlatformFileManager", "?Get@FPlatformFileManager@@SAAEAV1@XZ"),
    maybe("FindPlatformFile", "?FindPlatformFile@FPlatformFileManager@@QEAAPEAVIPlatformFile@@PEB_W@Z"),
    maybe("PakMount", "?Mount@FPakPlatformFile@@QEAA_NPEB_WI0_NPEAUFPakListEntry@1@@Z"),
    maybe("TransientPackage", "?GetTransientPackage@@YAPEAVUPackage@@XZ"),
    maybe("ObjectRename", "?Rename@UObject@@UEAA_NPEB_WPEAV1@I@Z"),
    maybe("ProjectSavedDir", "?ProjectSavedDir@FPaths@@SAAEBVFString@@XZ"),
    maybe("QueueWorldSave", "?AddWorldSaveToQueue@UAbioticGameInstance@@QEAAXPEAVUAbioticSave@@@Z"),
    maybe("QueuePlayerSave", "?AddPlayerSaveToQueue@UAbioticGameInstance@@QEAAXPEAVUAbioticSave@@@Z"),
    maybe("UgcLoad", "?LoadUGC@UUGCSubsystem@@AEAA_NV?$TSharedPtr@VIPlugin@@$00@@U?$TOptional@UFGenericModID@@@@@Z"),
    maybe("UgcAddFromPath", "?AddUGCFromPath@UUGCSubsystem@@QEAAXAEBVFString@@@Z"),
    maybe("ConsoleManager", "?Singleton@IConsoleManager@@0PEAU1@EA"),
    maybe("RegisterFloatCVar", "?RegisterConsoleVariable@FConsoleManager@@UEAAPEAVIConsoleVariable@@PEB_WM0I@Z"),
    maybe("RegisterBoolCVar", "?RegisterConsoleVariable@FConsoleManager@@UEAAPEAVIConsoleVariable@@PEB_W_N0I@Z"),
    maybe("GUObjectArray", "?GUObjectArray@@3VFUObjectArray@@A"),
    maybe("TextureCreateTransient", "?CreateTransient@UTexture2D@@SAPEAV1@HHW4EPixelFormat@@VFName@@V?$TArrayView@$$CBE_J@@@Z"),
    maybe("TextureUpdateResource", "?UpdateResource@UTexture@@UEAAXXZ"),
    maybe("TextureGetResource", "?GetResource@UTexture@@QEAAPEAVFTextureResource@@XZ"),
    maybe("Texture2DClass", "?GetPrivateStaticClass@UTexture2D@@CAPEAVUClass@@XZ"),
    maybe("MaterialClass", "?GetPrivateStaticClass@UMaterial@@CAPEAVUClass@@XZ"),
    maybe("MaterialRenderProxy", "?GetRenderProxy@UMaterial@@UEBAPEAVFMaterialRenderProxy@@XZ"),
    maybe("MaterialInstanceRenderProxy", "?GetRenderProxy@UMaterialInstance@@UEBAPEAVFMaterialRenderProxy@@XZ"),
    maybe("MaterialInterfaceClass", "?GetPrivateStaticClass@UMaterialInterface@@CAPEAVUClass@@XZ"),
    maybe("StaticFindObject", "?StaticFindObject@@YAPEAVUObject@@PEAVUClass@@PEAV1@PEB_W_N@Z"),
    maybe("StaticLoadObject", "?StaticLoadObject@@YAPEAVUObject@@PEAVUClass@@PEAV1@PEB_W2IPEAVUPackageMap@@_NPEBVFLinkerInstancingContext@@@Z"),
];

static Table: OnceLock<HashMap<String, usize>> = OnceLock::new();
static Context: OnceLock<(PathBuf, usize, PathBuf)> = OnceLock::new();
static Extra: Mutex<Option<HashMap<String, usize>>> = Mutex::new(None);

pub fn start(ExePath: &Path, Base: usize, Stamp: u32, CacheDir: &Path) -> Result<(), String> {
    let Found = loadSymbols(ExePath, Base, Stamp, Wanted, CacheDir)?;
    let _ = Table.set(Found);
    let _ = Context.set((ExePath.with_extension("pdb"), Base, CacheDir.join(format!("Symbols-{Stamp:08x}-lookups.txt"))));
    Ok(())
}

pub fn imageBase() -> usize {
    Context.get().map(|(_, Base, _)| *Base).unwrap_or(0)
}

fn extraCache() -> HashMap<String, usize> {
    let Some((_, _, CachePath)) = Context.get() else { return HashMap::new() };
    fs::read_to_string(CachePath)
        .unwrap_or_default()
        .lines()
        .filter_map(|Line| Line.split_once('\t'))
        .filter_map(|(Rva, Name)| usize::from_str_radix(Rva, 16).ok().map(|Rva| (Name.to_string(), Rva)))
        .collect()
}

pub fn lookupSymbol(Name: &str) -> Result<usize, String> {
    let Requested = Name.trim();
    if Requested.is_empty() {
        return Err("empty symbol name".into());
    }
    let Some((PdbPath, Base, CachePath)) = Context.get() else { return Err("symbols are not loaded yet".into()) };
    let mut Guard = Extra.lock().map_err(|_| "symbol cache is poisoned".to_string())?;
    let Cache = Guard.get_or_insert_with(extraCache);
    if let Some(Rva) = Cache.get(Requested) {
        return Ok(Base + Rva);
    }
    let (Prefix, Exact) = if Requested.starts_with('?') {
        (Requested.to_string(), true)
    } else if let Some((Owner, Function)) = Requested.rsplit_once("::") {
        (format!("?{Function}@{}@@", Owner.split("::").collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("@")), false)
    } else {
        (format!("?{Requested}@@"), false)
    };
    let Found = findPdbPublics(PdbPath, &Prefix)?;
    let Chosen = if Exact {
        Found.iter().find(|(Candidate, _)| Candidate == Requested).map(|(_, Rva)| *Rva)
    } else if Found.len() == 1 {
        Some(Found[0].1)
    } else {
        None
    };
    let Some(Rva) = Chosen else {
        if Found.is_empty() {
            return Err(format!("no symbol matches {Requested}"));
        }
        let Listed: Vec<String> = Found.iter().take(8).map(|(Candidate, _)| Candidate.clone()).collect();
        return Err(format!("{Requested} has {} overloads; pass the full name, one of: {}", Found.len(), Listed.join(" | ")));
    };
    Cache.insert(Requested.to_string(), Rva);
    let Text: String = Cache.iter().map(|(Key, Value)| format!("{Value:x}\t{Key}\n")).collect();
    let _ = fs::write(CachePath, Text);
    writeLog(&format!("symbol {Requested} resolved at rva {Rva:#x}"));
    Ok(Base + Rva)
}

pub fn address(Key: &str) -> usize {
    Table.get().and_then(|Found| Found.get(Key).copied()).unwrap_or(0)
}
