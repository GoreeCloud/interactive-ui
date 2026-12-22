/* C interface to the InteractiveUI core. See crates/bridge/src/exports.rs.
 *
 * Carry out one command from iui_input to reading iui_output on one thread. */
#ifndef INTERACTIVE_UI_H
#define INTERACTIVE_UI_H

#include <stddef.h>
#include <stdint.h>

/* Create a bridge. The handle is never 0. */
uint32_t iui_open(void);
/* Release a bridge and everything opened through it. */
void iui_close(uint32_t handle);
/* Reserve room for a UTF-8 JSON command of `length` bytes. */
uint8_t *iui_input(size_t length);
/* Run the command and return the length of the UTF-8 JSON reply. */
size_t iui_call(uint32_t handle);
/* The reply. Valid until the next command on this thread. */
const uint8_t *iui_output(void);

#endif
