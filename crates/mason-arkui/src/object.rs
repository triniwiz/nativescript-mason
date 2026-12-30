//! Reference counted objects with class inheritance, as GObject has them.

use crate::sys::ArkUI_NodeHandle;
use crate::widget::WidgetState;
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::marker::PhantomData;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};

pub mod gobject_ffi {
    pub enum GObject {}
}

pub struct Class {
    pub name: &'static str,
    pub parent: Option<&'static Class>,
}

impl Class {
    fn is_a(&'static self, other: &'static Class) -> bool {
        std::iter::successors(Some(self), |c| c.parent).any(|c| std::ptr::eq(c, other))
    }
}

/// What a class keeps for each of its objects.
pub trait Private {
    fn any(&self) -> &dyn Any;
    fn widget(&self) -> Option<&dyn crate::widget::Virtual> {
        None
    }
    fn dispose(&self) {}
    fn attach(&self, _owner: *const Instance) {}
}

pub struct Instance {
    class: &'static Class,
    private: Box<dyn Private>,
    pub(crate) widget: Option<Box<WidgetState>>,
    data: RefCell<HashMap<String, Box<dyn Any>>>,
    is_disposed: Cell<bool>,
    is_listed: Cell<bool>,
}

thread_local! {
    /// Objects by the address scripts know them by.
    static LISTED: RefCell<HashMap<usize, Weak<Instance>>> = RefCell::new(HashMap::new());
    /// Those scripts hold, and how often.
    static HELD: RefCell<HashMap<usize, (Object, u32)>> = RefCell::new(HashMap::new());
}

#[repr(transparent)]
pub struct Object(pub(crate) Rc<Instance>);

impl Clone for Object {
    fn clone(&self) -> Self {
        Object(self.0.clone())
    }
}

impl Drop for Object {
    fn drop(&mut self) {
        if Rc::strong_count(&self.0) == 1 && !self.0.is_disposed.replace(true) {
            self.0.private.dispose();
        }
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        if self.is_listed.get() {
            let address = self.address();
            let _ = LISTED.try_with(|l| l.borrow_mut().remove(&address));
        }
    }
}

struct Plain;
impl Private for Plain {
    fn any(&self) -> &dyn Any {
        self
    }
}

impl Instance {
    pub(crate) fn create(
        class: &'static Class,
        private: Box<dyn Private>,
        widget: Option<Box<WidgetState>>,
    ) -> Object {
        let instance = Rc::new(Instance {
            class,
            private,
            widget,
            data: RefCell::default(),
            is_disposed: Cell::new(false),
            is_listed: Cell::new(false),
        });
        instance.private.attach(Rc::as_ptr(&instance));
        Object(instance)
    }

    fn address(&self) -> usize {
        match &self.widget {
            Some(widget) => widget.node() as usize,
            None => self as *const Instance as usize,
        }
    }

    pub(crate) fn virtual_widget(&self) -> Option<&dyn crate::widget::Virtual> {
        self.private.widget()
    }
}

impl Object {
    #[allow(clippy::new_ret_no_self)]
    pub fn new<T: Constructible>() -> T {
        T::construct()
    }

    pub(crate) fn plain(class: &'static Class, widget: Option<Box<WidgetState>>) -> Object {
        Instance::create(class, Box::new(Plain), widget)
    }

    pub(crate) fn private<T: 'static>(&self) -> &T {
        self.0
            .private
            .any()
            .downcast_ref()
            .expect("an object of the class")
    }

    pub(crate) fn listed_address(&self) -> usize {
        let address = self.0.address();
        if !self.0.is_listed.replace(true) {
            LISTED.with(|l| l.borrow_mut().insert(address, Rc::downgrade(&self.0)));
        }
        address
    }

    pub(crate) fn from_address(address: usize) -> Option<Object> {
        LISTED
            .with(|l| l.borrow().get(&address).and_then(Weak::upgrade))
            .map(Object)
    }

    /// Forgets a widget whose node is gone, or used again.
    pub(crate) fn unlist(address: usize) {
        let held = HELD.with(|h| h.borrow_mut().remove(&address));
        if let Some(object) = Object::from_address(address) {
            object.0.is_listed.set(false);
            LISTED.with(|l| l.borrow_mut().remove(&address));
        }
        drop(held);
    }
}

pub fn hold(address: usize) {
    let Some(object) = Object::from_address(address) else {
        return;
    };
    HELD.with(|h| h.borrow_mut().entry(address).or_insert((object, 0)).1 += 1);
}

pub fn release(address: usize) {
    let dropped = HELD.with(|h| {
        let mut held = h.borrow_mut();
        let entry = held.get_mut(&address)?;
        entry.1 -= 1;
        (entry.1 == 0).then(|| held.remove(&address)).flatten()
    });
    drop(dropped);
}

pub trait ObjectType: Clone + 'static {
    type Raw;
    fn static_class() -> &'static Class;
    fn as_object(&self) -> &Object;
    fn from_object(object: Object) -> Self;
    fn as_ptr(&self) -> *mut Self::Raw {
        self.as_object().listed_address() as *mut Self::Raw
    }
}

pub trait Constructible: ObjectType {
    fn construct() -> Self;
}

/// # Safety
/// The class has to extend `T`'s.
pub unsafe trait IsA<T: ObjectType>: ObjectType {}

unsafe impl<T: ObjectType> IsA<T> for T {}

#[macro_export]
macro_rules! class {
    ($(#[$meta:meta])* $vis:vis struct $name:ident: $raw:ty $(, $parent:ty)*) => {
        $(#[$meta])*
        #[repr(transparent)]
        #[derive(Clone)]
        $vis struct $name($crate::glib::Object);

        impl $crate::glib::ObjectType for $name {
            type Raw = $raw;
            fn static_class() -> &'static $crate::glib::Class {
                static CLASS: std::sync::OnceLock<$crate::glib::Class> = std::sync::OnceLock::new();
                #[allow(unused_mut, unused_assignments)]
                CLASS.get_or_init(|| {
                    let mut parent = None;
                    $(if parent.is_none() { parent = Some(<$parent as $crate::glib::ObjectType>::static_class()); })*
                    $crate::glib::Class { name: stringify!($name), parent }
                })
            }
            fn as_object(&self) -> &$crate::glib::Object {
                &self.0
            }
            fn from_object(object: $crate::glib::Object) -> Self {
                $name(object)
            }
        }

        unsafe impl $crate::glib::IsA<$crate::glib::Object> for $name {}
        $(unsafe impl $crate::glib::IsA<$parent> for $name {})*

        impl<T: $crate::glib::ObjectType> PartialEq<T> for $name {
            fn eq(&self, other: &T) -> bool {
                self.0.same(other.as_object())
            }
        }
        impl Eq for $name {}
        impl std::hash::Hash for $name {
            fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
                std::hash::Hash::hash(&self.0, state);
            }
        }
        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                std::fmt::Debug::fmt(&self.0, f)
            }
        }
    };
}

impl Object {
    #[doc(hidden)]
    pub fn same(&self, other: &Object) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl ObjectType for Object {
    type Raw = gobject_ffi::GObject;
    fn static_class() -> &'static Class {
        static CLASS: Class = Class {
            name: "Object",
            parent: None,
        };
        &CLASS
    }
    fn as_object(&self) -> &Object {
        self
    }
    fn from_object(object: Object) -> Self {
        object
    }
}

impl<T: ObjectType> PartialEq<T> for Object {
    fn eq(&self, other: &T) -> bool {
        self.same(other.as_object())
    }
}
impl Eq for Object {}
impl std::hash::Hash for Object {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        Rc::as_ptr(&self.0).hash(state);
    }
}
impl std::fmt::Debug for Object {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}({:p})", self.0.class.name, Rc::as_ptr(&self.0))
    }
}

pub trait Cast: ObjectType {
    fn is<T: ObjectType>(&self) -> bool {
        self.as_object().0.class.is_a(T::static_class())
    }
    fn upcast<T: ObjectType>(self) -> T
    where
        Self: IsA<T>,
    {
        T::from_object(self.as_object().clone())
    }
    fn upcast_ref<T: ObjectType>(&self) -> &T
    where
        Self: IsA<T>,
    {
        reinterpret(self)
    }
    fn downcast<T: ObjectType>(self) -> Result<T, Self> {
        if self.is::<T>() {
            Ok(T::from_object(self.as_object().clone()))
        } else {
            Err(self)
        }
    }
    fn downcast_ref<T: ObjectType>(&self) -> Option<&T> {
        self.is::<T>().then(|| reinterpret(self))
    }
}

impl<T: ObjectType> Cast for T {}

/// Every wrapper is transparent over the same object.
fn reinterpret<A: ObjectType, B: ObjectType>(a: &A) -> &B {
    unsafe { &*(a.as_object() as *const Object as *const B) }
}

pub trait CastNone {
    fn and_downcast<T: ObjectType>(self) -> Option<T>;
}

impl<A: ObjectType> CastNone for Option<A> {
    fn and_downcast<T: ObjectType>(self) -> Option<T> {
        self.and_then(|a| a.downcast().ok())
    }
}

pub trait ObjectExt: ObjectType {
    fn downgrade(&self) -> WeakRef<Self> {
        let weak = WeakRef::new();
        weak.set(Some(self));
        weak
    }

    /// # Safety
    /// `T` has to be the type it was set with.
    unsafe fn data<T: 'static>(&self, key: &str) -> Option<NonNull<T>> {
        self.as_object()
            .0
            .data
            .borrow()
            .get(key)
            .and_then(|d| d.downcast_ref::<T>())
            .map(NonNull::from)
    }

    /// # Safety
    /// Nothing may still use what was there.
    unsafe fn set_data<T: 'static>(&self, key: &str, value: T) {
        let before = self
            .as_object()
            .0
            .data
            .borrow_mut()
            .insert(key.to_string(), Box::new(value));
        drop(before);
    }

    /// # Safety
    /// `T` has to be the type it was set with.
    unsafe fn steal_data<T: 'static>(&self, key: &str) -> Option<T> {
        let taken = self.as_object().0.data.borrow_mut().remove(key)?;
        taken.downcast().ok().map(|b| *b)
    }
}

impl<T: ObjectType> ObjectExt for T {}

pub struct WeakRef<T: ObjectType>(RefCell<Weak<Instance>>, PhantomData<T>);

impl<T: ObjectType> WeakRef<T> {
    pub const fn new() -> Self {
        WeakRef(RefCell::new(Weak::new()), PhantomData)
    }
    pub fn set(&self, object: Option<&T>) {
        self.0
            .replace(object.map_or_else(Weak::new, |o| Rc::downgrade(&o.as_object().0)));
    }
    pub fn upgrade(&self) -> Option<T> {
        self.even_disposed()
            .filter(|o| !o.as_object().0.is_disposed.get())
    }
    /// It may be about to go, and still take its parts down.
    pub(crate) fn even_disposed(&self) -> Option<T> {
        self.0.borrow().upgrade().map(|o| T::from_object(Object(o)))
    }
}

impl<T: ObjectType> Default for WeakRef<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: ObjectType> Clone for WeakRef<T> {
    fn clone(&self) -> Self {
        WeakRef(RefCell::new(self.0.borrow().clone()), PhantomData)
    }
}

pub mod translate {
    use super::*;

    pub trait FromAddress {
        fn from_address(address: usize) -> Self;
    }

    impl<T: ObjectType> FromAddress for T {
        fn from_address(address: usize) -> T {
            let object = Object::from_address(address).unwrap_or_else(|| {
                crate::widget::foreign(address as ArkUI_NodeHandle)
                    .as_object()
                    .clone()
            });
            T::from_object(object)
        }
    }

    /// # Safety
    /// The pointer has to be one of a live object or node.
    pub unsafe fn from_glib_none<P, T: FromAddress>(pointer: *mut P) -> T {
        T::from_address(pointer as usize)
    }

    pub trait IntoGlibPtr<P> {
        fn into_glib_ptr(self) -> *mut P;
    }

    impl<T: ObjectType> IntoGlibPtr<T::Raw> for T {
        fn into_glib_ptr(self) -> *mut T::Raw {
            let pointer = self.as_ptr();
            hold(pointer as usize);
            pointer
        }
    }

    pub trait IntoGlib {
        fn into_glib(self) -> i32;
    }
}

/// The part of a class written outside this crate.
#[repr(C)]
pub struct Subclass<T> {
    owner: Cell<*const Instance>,
    imp: T,
}

impl<T> Subclass<T> {
    pub(crate) fn new(imp: T) -> Self {
        Subclass {
            owner: Cell::new(std::ptr::null()),
            imp,
        }
    }
    pub(crate) fn imp(&self) -> &T {
        &self.imp
    }
    pub(crate) fn set_owner(&self, owner: *const Instance) {
        self.owner.set(owner);
    }
    fn owner_of(imp: &T) -> Object {
        unsafe {
            let subclass = (imp as *const T as *const u8)
                .sub(std::mem::offset_of!(Subclass<T>, imp))
                as *const Subclass<T>;
            let owner = (*subclass).owner.get();
            Rc::increment_strong_count(owner);
            Object(Rc::from_raw(owner))
        }
    }
}

pub trait ObjectSubclassType {
    type Class;
}

#[derive(Default)]
pub struct ClassSetup;

impl<T: ObjectSubclass> ObjectSubclassType for T {
    type Class = ClassSetup;
}

pub trait ObjectSubclass: ObjectSubclassType + Default + 'static {
    const NAME: &'static str;
    type Type: ObjectType;
    type ParentType: ObjectType;
    fn class_init(_class: &mut Self::Class) {}
}

pub trait ObjectImpl: ObjectSubclass {
    fn constructed(&self) {}
    fn dispose(&self) {}
}

pub trait ObjectImplExt: ObjectImpl {
    fn parent_constructed(&self) {}
}

impl<T: ObjectImpl> ObjectImplExt for T {}

pub trait ObjectSubclassExt: ObjectSubclass {
    fn obj(&self) -> Self::Type {
        Self::Type::from_object(Subclass::owner_of(self))
    }
}

impl<T: ObjectSubclass> ObjectSubclassExt for T {}

pub trait ObjectSubclassIsExt: ObjectType {
    type Subclass: ObjectSubclass;
    fn imp(&self) -> &Self::Subclass {
        self.as_object().private::<Subclass<Self::Subclass>>().imp()
    }
}

impl<T: ObjectImpl> Private for Subclass<T> {
    fn any(&self) -> &dyn Any {
        self
    }
    fn dispose(&self) {
        self.imp.dispose();
    }
    fn attach(&self, owner: *const Instance) {
        self.set_owner(owner);
    }
}

#[doc(hidden)]
pub fn construct_object<T: ObjectImpl>() -> T::Type {
    let object = Instance::create(
        T::Type::static_class(),
        Box::new(Subclass::new(T::default())),
        None,
    );
    object.private::<Subclass<T>>().imp().constructed();
    T::Type::from_object(object)
}

#[macro_export]
macro_rules! wrapper {
    ($(#[$meta:meta])* $vis:vis struct $name:ident(ObjectSubclass<$imp:ty>) @extends $parent:ty, @implements $($also:ty),* $(,)?;) => {
        $crate::class!($(#[$meta])* $vis struct $name: $crate::ffi::GtkWidget, $parent);
        $crate::subclassed!($name, $imp, $crate::widget::construct_widget::<$imp>());
    };
    ($(#[$meta:meta])* $vis:vis struct $name:ident(ObjectSubclass<$imp:ty>);) => {
        $crate::class!($(#[$meta])* $vis struct $name: $crate::glib::gobject_ffi::GObject);
        $crate::subclassed!($name, $imp, $crate::glib::construct_object::<$imp>());
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! subclassed {
    ($name:ident, $imp:ty, $construct:expr) => {
        impl $crate::glib::ObjectSubclassIsExt for $name {
            type Subclass = $imp;
        }
        impl $crate::glib::Constructible for $name {
            fn construct() -> Self {
                $construct
            }
        }
    };
}
