// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

/*
 * This is a lock-free append-only list, it is used as an implementation
 * detail of the UserDataMap.
 *
 * It was extracted from https://github.com/Diggsey/lockless under MIT license
 * Copyright © Diggory Blake <diggsey@googlemail.com>
 */

use std::sync::atomic::{AtomicPtr, Ordering};
use std::{mem, ptr};

type NodePtr<T> = Option<Box<Node<T>>>;

#[derive(Debug)]
struct Node<T> {
    value: T,
    next: AppendList<T>,
}

#[derive(Debug)]
pub struct AppendList<T>(AtomicPtr<Node<T>>);

impl<T> AppendList<T> {
    fn node_into_raw(ptr: NodePtr<T>) -> *mut Node<T> {
        match ptr {
            Some(b) => Box::into_raw(b),
            None => ptr::null_mut(),
        }
    }
    unsafe fn node_from_raw(ptr: *mut Node<T>) -> NodePtr<T> {
        if ptr.is_null() {
            None
        } else {
            Some(unsafe { Box::from_raw(ptr) })
        }
    }

    fn new_internal(ptr: NodePtr<T>) -> Self {
        AppendList(AtomicPtr::new(Self::node_into_raw(ptr)))
    }

    pub fn new() -> Self {
        Self::new_internal(None)
    }

    pub fn append(&self, value: T) {
        self.append_list(AppendList::new_internal(Some(Box::new(Node {
            value,
            next: AppendList::new(),
        }))));
    }

    unsafe fn append_ptr(&self, p: *mut Node<T>) {
        loop {
            match self
                .0
                .compare_exchange_weak(ptr::null_mut(), p, Ordering::AcqRel, Ordering::Acquire)
            {
                Ok(_) => return,
                Err(head) => {
                    if !head.is_null() {
                        return unsafe { (*head).next.append_ptr(p) };
                    }
                }
            }
        }
    }

    pub fn append_list(&self, other: AppendList<T>) {
        let p = other.0.load(Ordering::Acquire);
        mem::forget(other);
        unsafe { self.append_ptr(p) };
    }

    pub fn iter(&self) -> AppendListIterator<'_, T> {
        AppendListIterator(&self.0)
    }

    pub fn iter_mut(&mut self) -> AppendListMutIterator<'_, T> {
        AppendListMutIterator(&mut self.0)
    }
}

impl<'a, T> IntoIterator for &'a AppendList<T> {
    type Item = &'a T;
    type IntoIter = AppendListIterator<'a, T>;

    fn into_iter(self) -> AppendListIterator<'a, T> {
        self.iter()
    }
}

impl<'a, T> IntoIterator for &'a mut AppendList<T> {
    type Item = &'a mut T;
    type IntoIter = AppendListMutIterator<'a, T>;

    fn into_iter(self) -> AppendListMutIterator<'a, T> {
        self.iter_mut()
    }
}

impl<T> Drop for AppendList<T> {
    fn drop(&mut self) {
        unsafe { Self::node_from_raw(mem::replace(self.0.get_mut(), ptr::null_mut())) };
    }
}

impl<T> Default for AppendList<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug)]
pub struct AppendListIterator<'a, T>(&'a AtomicPtr<Node<T>>);

impl<'a, T: 'a> Iterator for AppendListIterator<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<&'a T> {
        let p = self.0.load(Ordering::Acquire);
        if p.is_null() {
            None
        } else {
            unsafe {
                self.0 = &(*p).next.0;
                Some(&(*p).value)
            }
        }
    }
}

#[derive(Debug)]
pub struct AppendListMutIterator<'a, T>(&'a mut AtomicPtr<Node<T>>);

impl<'a, T: 'a> Iterator for AppendListMutIterator<'a, T> {
    type Item = &'a mut T;

    fn next(&mut self) -> Option<&'a mut T> {
        let p = self.0.load(Ordering::Acquire);
        if p.is_null() {
            None
        } else {
            unsafe {
                self.0 = &mut (*p).next.0;
                Some(&mut (*p).value)
            }
        }
    }
}
