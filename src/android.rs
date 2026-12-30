use crate::App;
use chrono::NaiveDate;
use jni::{
    objects::{JClass, JString},
    sys::{jboolean, jbyteArray, jfloat, jint, jlong},
    JNIEnv,
};
use std::path::PathBuf;

// All callbacks run on the activity's UI thread. The handle belongs to one
// Activity from onCreate to onDestroy and is never shared with a worker.
fn date(epoch: jint) -> NaiveDate {
    NaiveDate::from_epoch_days(epoch).expect("Android LocalDate")
}

#[no_mangle]
pub extern "system" fn Java_ru_dniza_calendar_MainActivity_create(
    mut env: JNIEnv,
    _class: JClass,
    dir: JString,
    epoch: jint,
    time: jlong,
) -> jlong {
    let base: String = env.get_string(&dir).expect("files directory").into();
    let app = App::new(PathBuf::from(base).join("calendar.json"), date(epoch), time);
    Box::into_raw(Box::new(app)) as jlong
}
#[no_mangle]
pub unsafe extern "system" fn Java_ru_dniza_calendar_MainActivity_frame(
    env: JNIEnv,
    _class: JClass,
    handle: jlong,
    h: jfloat,
    now: jlong,
    anim: jboolean,
) -> jbyteArray {
    let data = (&mut *(handle as *mut App)).frame(h, now, anim != 0);
    env.byte_array_from_slice(&data)
        .expect("display list")
        .into_raw()
}
#[no_mangle]
pub unsafe extern "system" fn Java_ru_dniza_calendar_MainActivity_event(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
    kind: jint,
    x: jfloat,
    y: jfloat,
    now: jlong,
) -> jboolean {
    (&mut *(handle as *mut App)).event(kind, x, y, now) as jboolean
}
#[no_mangle]
pub unsafe extern "system" fn Java_ru_dniza_calendar_MainActivity_pinch(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
    x: jfloat,
    y: jfloat,
    span: jfloat,
) {
    (&mut *(handle as *mut App)).pinch(x, y, span);
}
#[no_mangle]
pub unsafe extern "system" fn Java_ru_dniza_calendar_MainActivity_updateDay(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
    epoch: jint,
) {
    (&mut *(handle as *mut App)).update_day(date(epoch));
}
#[no_mangle]
pub unsafe extern "system" fn Java_ru_dniza_calendar_MainActivity_destroy(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) {
    if handle != 0 {
        drop(Box::from_raw(handle as *mut App));
    }
}
