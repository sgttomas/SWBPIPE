//! Compiled additions to the native session. A module and its declaration have the same stem.
use crate::{Handler, Layer, Service, command_ingress::Request};
use serde_json::Value;
use std::{
    any::{Any, TypeId},
    collections::{BTreeMap, HashMap},
    path::PathBuf,
};
use swbpipe_model_records::model::Model;

automod::dir!("src/services");
inventory::collect!(Registration);

#[derive(Default)]
pub(crate) struct State(HashMap<TypeId, Box<dyn Any + Send>>);

impl State {
    pub(crate) fn get<T: Default + Send + 'static>(&mut self) -> &mut T {
        self.0
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Box::<T>::default())
            .downcast_mut::<T>()
            .expect("state is indexed by its own type")
    }
}

pub(crate) struct Context<'a> {
    pub layer: Layer,
    pub model: &'a Model,
    pub revision: u64,
    pub state: &'a mut State,
}

pub(crate) type Answer = Result<Value, String>;
pub(crate) type Choice = Result<Option<PathBuf>, String>;
pub(crate) type Save = Box<dyn FnOnce(&dyn Fn() -> Choice) -> Answer + Send>;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Dialog {
    pub title: &'static str,
    pub file: &'static str,
    pub filter: &'static str,
    pub extension: &'static str,
}

#[derive(Debug)]
pub(crate) enum Implementation {
    Read(fn(Context<'_>, &Request) -> Answer),
    ChooseSave(Dialog, fn(Context<'_>, &Request) -> Result<Save, String>),
}

#[derive(Debug)]
pub(crate) struct Registration {
    pub module: &'static str,
    pub implementation: Implementation,
    pub integers: &'static [&'static [&'static str]],
}

impl Registration {
    fn name(&self) -> &'static str {
        self.module.rsplit("::").next().unwrap()
    }

    fn handler(&self) -> Handler {
        match self.implementation {
            Implementation::Read(_) => Handler::SessionRead,
            Implementation::ChooseSave(..) => Handler::ChooseSave,
        }
    }
}

pub(crate) type Implementations = BTreeMap<&'static str, &'static Registration>;

pub(crate) fn bind(services: &BTreeMap<String, Service>) -> Result<Implementations, String> {
    let mut found = BTreeMap::new();
    for entry in inventory::iter::<Registration> {
        let name = entry.name();
        if !services
            .get(name)
            .is_some_and(|s| s.handler == entry.handler())
        {
            return Err(format!(
                "Missing or incompatible service declaration for {name}"
            ));
        }
        if found.insert(name, entry).is_some() {
            return Err(format!("Duplicate service implementation for {name}"));
        }
    }
    for service in services.values() {
        if matches!(service.handler, Handler::SessionRead | Handler::ChooseSave)
            && !found.contains_key(service.name.as_str())
        {
            return Err(format!(
                "Missing service implementation for {}",
                service.name
            ));
        }
    }
    Ok(found)
}
