use crate::addresses::address;
use crate::names::makeFName;
use crate::objects::addToRoot;
use crate::reflect::findPropertyDeep;
use crate::names::classOf;

type CreateTransientFn = unsafe extern "system" fn(i32, i32, u32, u64, *const [usize; 2]) -> usize;
type UpdateResourceFn = unsafe extern "system" fn(usize);
type GetResourceFn = unsafe extern "system" fn(usize) -> usize;

const PixelFormatBgra8: u32 = 2;
const FilterNearest: u8 = 0;

pub fn createTexture(Width: u32, Height: u32, Bgra: &[u8], Name: &str, Nearest: bool) -> usize {
    let (Create, Update) = (address("TextureCreateTransient"), address("TextureUpdateResource"));
    if Create == 0 || Update == 0 || Width == 0 || Height == 0 || Bgra.len() < (Width * Height * 4) as usize {
        return 0;
    }
    let View = [Bgra.as_ptr() as usize, (Width * Height * 4) as usize];
    unsafe {
        let Call: CreateTransientFn = std::mem::transmute(Create);
        let Texture = Call(Width as i32, Height as i32, PixelFormatBgra8, makeFName(Name), &View);
        if Texture == 0 {
            return 0;
        }
        if Nearest && let Some(Filter) = findPropertyDeep(classOf(Texture), "Filter") {
            *((Texture + Filter.Offset) as *mut u8) = FilterNearest;
        }
        let Refresh: UpdateResourceFn = std::mem::transmute(Update);
        Refresh(Texture);
        addToRoot(Texture);
        Texture
    }
}

pub fn textureResource(Texture: usize) -> usize {
    let Get = address("TextureGetResource");
    if Get == 0 || Texture == 0 {
        return 0;
    }
    unsafe {
        let Call: GetResourceFn = std::mem::transmute(Get);
        Call(Texture)
    }
}
