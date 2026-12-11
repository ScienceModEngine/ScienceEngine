use crate::engine::{Object, library, world};
use crate::table::List;

const NavigationLibrary: &str = "/Script/NavigationSystem.Default__NavigationSystemV1";

pub fn randomPoint(Origin: [f64; 3], Radius: f32) -> Option<[f64; 3]> {
    let (Library, Context) = (library(NavigationLibrary)?, world()?);
    let mut Result = Library.call("K2_GetRandomReachablePointInRadius", |Arguments| {
        Arguments.setObject("WorldContextObject", Context);
        Arguments.set::<[f64; 3]>("Origin", Origin);
        Arguments.set::<f32>("Radius", Radius);
    })?;
    if Result.getBool("ReturnValue") != Some(true) {
        return None;
    }
    Result.get::<[f64; 3]>("RandomLocation")
}

pub fn project(Point: [f64; 3], Extent: [f64; 3]) -> Option<[f64; 3]> {
    let (Library, Context) = (library(NavigationLibrary)?, world()?);
    let mut Result = Library.call("K2_ProjectPointToNavigation", |Arguments| {
        Arguments.setObject("WorldContextObject", Context);
        Arguments.set::<[f64; 3]>("Point", Point);
        Arguments.set::<[f64; 3]>("QueryExtent", Extent);
    })?;
    if Result.getBool("ReturnValue") != Some(true) {
        return None;
    }
    Result.get::<[f64; 3]>("ProjectedLocation")
}

pub fn path(From: [f64; 3], To: [f64; 3]) -> Vec<[f64; 3]> {
    let (Some(Library), Some(Context)) = (library(NavigationLibrary), world()) else { return Vec::new() };
    let Found = Library
        .call("FindPathToLocationSynchronously", |Arguments| {
            Arguments.setObject("WorldContextObject", Context);
            Arguments.set::<[f64; 3]>("PathStart", From);
            Arguments.set::<[f64; 3]>("PathEnd", To);
        })
        .and_then(|mut Result| Result.getObject("ReturnValue"));
    let Some(Points) = Found.and_then(|Route: Object| List::of(Route, "PathPoints")) else { return Vec::new() };
    (0..Points.len()).filter_map(|Index| Points.get::<[f64; 3]>(Index)).collect()
}

pub fn pathLength(From: [f64; 3], To: [f64; 3]) -> Option<f64> {
    let Points = path(From, To);
    if Points.len() < 2 {
        return None;
    }
    Some(Points.windows(2).map(|Pair| ((Pair[1][0] - Pair[0][0]).powi(2) + (Pair[1][1] - Pair[0][1]).powi(2) + (Pair[1][2] - Pair[0][2]).powi(2)).sqrt()).sum())
}

pub fn available(Near: [f64; 3]) -> bool {
    project(Near, [200.0, 200.0, 400.0]).is_some()
}
