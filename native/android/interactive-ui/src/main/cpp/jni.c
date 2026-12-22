/* Passes byte arrays between Kotlin and the InteractiveUI core.
 *
 * Every rule lives in the core. This file only copies a command into memory
 * the core provides and copies the reply back. */
#include <jni.h>
#include <limits.h>

#include "interactive_ui.h"

#define NATIVE(name) Java_com_goreecloud_interactiveui_Native_##name

JNIEXPORT jint JNICALL NATIVE(open)(JNIEnv *env, jclass type) {
    (void)env;
    (void)type;
    return (jint)iui_open();
}

JNIEXPORT void JNICALL NATIVE(close)(JNIEnv *env, jclass type, jint handle) {
    (void)env;
    (void)type;
    iui_close((uint32_t)handle);
}

JNIEXPORT jbyteArray JNICALL NATIVE(call)(JNIEnv *env, jclass type, jint handle, jbyteArray command) {
    (void)type;
    if (command == NULL) {
        return NULL;
    }
    jsize length = (*env)->GetArrayLength(env, command);
    uint8_t *input = iui_input((size_t)length);
    (*env)->GetByteArrayRegion(env, command, 0, length, (jbyte *)input);
    if ((*env)->ExceptionCheck(env)) {
        return NULL;
    }
    size_t size = iui_call((uint32_t)handle);
    if (size > INT_MAX) {
        return NULL;
    }
    /* NULL here means that Java has thrown OutOfMemoryError. */
    jbyteArray reply = (*env)->NewByteArray(env, (jsize)size);
    if (reply != NULL) {
        (*env)->SetByteArrayRegion(env, reply, 0, (jsize)size, (const jbyte *)iui_output());
    }
    return reply;
}
