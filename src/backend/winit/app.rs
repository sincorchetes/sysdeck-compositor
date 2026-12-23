// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The application handler that receives the winit events

use super::*;
use winit::dpi::{PhysicalPosition, PhysicalSize};

#[cfg(test)]
mod gesture_tests;
#[cfg(test)]
mod key_tests;
#[cfg(test)]
mod tests;

pub(super) struct WinitEventLoopApp<'a, F: FnMut(WinitEvent)> {
    pub(super) inner: &'a mut WinitEventLoopInner,
    pub(super) callback: F,
}

impl<F: FnMut(WinitEvent)> WinitEventLoopApp<'_, F> {
    pub(super) fn timestamp(&self) -> InputTime {
        // TODO Get input time from X11 or Wayland?
        InputTime::now()
    }
}

impl<F: FnMut(WinitEvent)> ApplicationHandler for WinitEventLoopApp<'_, F> {
    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        if self.inner.window.is_none() {
            match event_loop.create_window(self.inner.window_attributes.clone()) {
                Ok(window) => self.inner.window = Some(Arc::from(window)),
                Err(err) => self.inner.window_create_error = Some(err.into()),
            }

            (self.callback)(WinitEvent::Input(InputEvent::DeviceAdded {
                device: WinitVirtualDevice,
            }));
        }
    }

    fn window_event(&mut self, _event_loop: &dyn ActiveEventLoop, _window_id: WindowId, event: WindowEvent) {
        let Some(window) = self.inner.window.as_ref() else {
            return;
        };
        let surface_size = window.surface_size();

        self.handle_window_event(surface_size, event);
    }
}

/// The position of a point of a surface as a fraction of the size of the surface
///
/// A surface with no width or height counts as one pixel there, so the answer is never infinite.
pub(super) fn relative_position(
    position: PhysicalPosition<f64>,
    surface_size: PhysicalSize<u32>,
) -> RelativePosition {
    RelativePosition::new(
        position.x / surface_size.width.max(1) as f64,
        position.y / surface_size.height.max(1) as f64,
    )
}

impl<F: FnMut(WinitEvent)> WinitEventLoopApp<'_, F> {
    pub(super) fn handle_window_event(&mut self, surface_size: PhysicalSize<u32>, event: WindowEvent) {
        match event {
            WindowEvent::SurfaceResized(size) => {
                trace!("Resizing window to {size:?}");
                let (w, h): (i32, i32) = size.into();

                (self.callback)(WinitEvent::Resized {
                    size: (w, h).into(),
                    scale_factor: self.inner.scale_factor,
                });
            }
            WindowEvent::ScaleFactorChanged {
                scale_factor: new_scale_factor,
                ..
            } => {
                trace!("Scale factor changed to {new_scale_factor}");
                self.inner.scale_factor = new_scale_factor;
                let (w, h): (i32, i32) = surface_size.into();
                (self.callback)(WinitEvent::Resized {
                    size: (w, h).into(),
                    scale_factor: self.inner.scale_factor,
                });
            }
            WindowEvent::RedrawRequested => {
                (self.callback)(WinitEvent::Redraw);
            }
            WindowEvent::CloseRequested => {
                (self.callback)(WinitEvent::CloseRequested);
            }
            WindowEvent::Focused(focused) => {
                (self.callback)(WinitEvent::Focus(focused));
            }
            WindowEvent::KeyboardInput {
                event, is_synthetic, ..
            } if !is_synthetic && !event.repeat => {
                match event.state {
                    ElementState::Pressed => self.inner.key_counter += 1,
                    ElementState::Released => {
                        self.inner.key_counter = self.inner.key_counter.saturating_sub(1);
                    }
                };

                let scancode = event.physical_key.to_scancode().unwrap_or(0);
                let event = InputEvent::Keyboard {
                    event: WinitKeyboardInputEvent {
                        time: self.timestamp(),
                        key: scancode,
                        count: self.inner.key_counter,
                        state: event.state,
                    },
                };
                (self.callback)(WinitEvent::Input(event));
            }
            WindowEvent::PointerMoved { position, source, .. } => {
                let relative_position = relative_position(position, surface_size);

                match source {
                    PointerSource::Mouse => {
                        let event = InputEvent::PointerMotionAbsolute {
                            event: WinitMouseMovedEvent {
                                time: self.timestamp(),
                                position: relative_position,
                                global_position: position,
                            },
                        };
                        (self.callback)(WinitEvent::Input(event));
                    }
                    PointerSource::Touch { finger_id, force: _ } => {
                        let event = InputEvent::TouchMotion {
                            event: WinitTouchMovedEvent {
                                time: self.timestamp(),
                                position: relative_position,
                                global_position: position,
                                id: finger_id.into_raw() as u64,
                            },
                        };
                        (self.callback)(WinitEvent::Input(event));
                    }
                    // TODO Handle tablet events
                    PointerSource::TabletTool { .. } => {}
                    _ => (),
                }
            }
            WindowEvent::MouseWheel { delta, source, .. } => {
                let event = InputEvent::PointerAxis {
                    event: WinitMouseWheelEvent {
                        time: self.timestamp(),
                        delta,
                        source,
                    },
                };
                (self.callback)(WinitEvent::Input(event));
            }
            WindowEvent::PointerButton {
                state,
                button,
                position,
                ..
            } => {
                match button {
                    ButtonSource::Mouse(button) => {
                        let event = InputEvent::PointerButton {
                            event: WinitMouseInputEvent {
                                time: self.timestamp(),
                                button,
                                state,
                            },
                        };
                        (self.callback)(WinitEvent::Input(event));
                    }
                    ButtonSource::Touch { finger_id, force: _ } => match state {
                        ElementState::Pressed => {
                            let event = InputEvent::TouchDown {
                                event: WinitTouchStartedEvent {
                                    time: self.timestamp(),
                                    global_position: position,
                                    position: relative_position(position, surface_size),
                                    id: finger_id.into_raw() as u64,
                                },
                            };

                            (self.callback)(WinitEvent::Input(event));
                        }
                        ElementState::Released => {
                            let event = InputEvent::TouchMotion {
                                event: WinitTouchMovedEvent {
                                    time: self.timestamp(),
                                    position: relative_position(position, surface_size),
                                    global_position: position,
                                    id: finger_id.into_raw() as u64,
                                },
                            };
                            (self.callback)(WinitEvent::Input(event));

                            let event = InputEvent::TouchUp {
                                event: WinitTouchEndedEvent {
                                    time: self.timestamp(),
                                    id: finger_id.into_raw() as u64,
                                },
                            };

                            (self.callback)(WinitEvent::Input(event));
                        }
                    },
                    // TODO Handle tablet events
                    ButtonSource::TabletTool { .. } => {}
                    _ => {}
                }
            }
            WindowEvent::PointerLeft {
                kind: PointerKind::Touch(finger_id),
                ..
            } => {
                let event = InputEvent::TouchCancel {
                    event: WinitTouchCancelledEvent {
                        time: self.timestamp(),
                        id: finger_id.into_raw() as u64,
                    },
                };
                (self.callback)(WinitEvent::Input(event));
            }
            WindowEvent::RotationGesture { delta, phase, .. } => match phase {
                TouchPhase::Started => {
                    self.inner.pinch_gesture_state.take_pending();
                }
                TouchPhase::Moved => self.inner.pinch_gesture_state.push_rotation(delta as f64),
                _ => {
                    self.inner.pinch_gesture_state.take_pending();
                }
            },
            WindowEvent::PanGesture { delta, phase, .. } => {
                match phase {
                    TouchPhase::Started => {
                        self.inner.pinch_gesture_state.take_pending();
                    }
                    TouchPhase::Moved => {
                        let logical_delta: LogicalPosition<f64> = delta.to_logical(self.inner.scale_factor);
                        self.inner.pinch_gesture_state.push_pan(logical_delta);
                    }
                    _ => {
                        self.inner.pinch_gesture_state.take_pending();
                    }
                };
            }
            WindowEvent::HoldGesture { phase, .. } => {
                let event = match phase {
                    TouchPhase::Started => Some(InputEvent::GestureHoldBegin {
                        event: WinitGestureHoldBeginEvent {
                            time: self.timestamp(),
                        },
                    }),
                    TouchPhase::Moved => None,
                    TouchPhase::Ended => Some(InputEvent::GestureHoldEnd {
                        event: WinitGestureHoldEndEvent {
                            time: self.timestamp(),
                            cancelled: false,
                        },
                    }),
                    TouchPhase::Cancelled => Some(InputEvent::GestureHoldEnd {
                        event: WinitGestureHoldEndEvent {
                            time: self.timestamp(),
                            cancelled: true,
                        },
                    }),
                };

                if let Some(event) = event {
                    (self.callback)(WinitEvent::Input(event));
                }
            }
            WindowEvent::PinchGesture { delta, phase, .. } => {
                let event = match phase {
                    TouchPhase::Started => {
                        self.inner.pinch_gesture_state.reset();
                        InputEvent::GesturePinchBegin {
                            event: WinitGesturePinchBeginEvent {
                                time: self.timestamp(),
                            },
                        }
                    }
                    TouchPhase::Moved => {
                        self.inner.pinch_gesture_state.push_scale(delta);
                        let (rotation, pan) = self.inner.pinch_gesture_state.take_pending();
                        InputEvent::GesturePinchUpdate {
                            event: WinitGesturePinchUpdateEvent {
                                time: self.timestamp(),
                                scale: self.inner.pinch_gesture_state.scale,
                                rotation,
                                delta_x: pan.x,
                                delta_y: pan.y,
                            },
                        }
                    }
                    TouchPhase::Ended => InputEvent::GesturePinchEnd {
                        event: WinitGesturePinchEndEvent {
                            time: self.timestamp(),
                            cancelled: false,
                        },
                    },
                    TouchPhase::Cancelled => InputEvent::GesturePinchEnd {
                        event: WinitGesturePinchEndEvent {
                            time: self.timestamp(),
                            cancelled: true,
                        },
                    },
                };
                (self.callback)(WinitEvent::Input(event));
            }
            _ => (),
        }
    }
}
