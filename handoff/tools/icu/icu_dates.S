// The Rust code calls ICU by the unversioned names that Windows exports. On
// Linux each name carries the ICU version, so these forward to it.
#define JOIN2(name, version) name##_##version
#define JOIN(name, version) JOIN2(name, version)
#define FORWARD(name) .globl name; .type name, @function; name: jmp JOIN(name, ICU_VERSION)@PLT

.text
FORWARD(ucal_open)
FORWARD(ucal_close)
FORWARD(ucal_setMillis)
FORWARD(ucal_getMillis)
FORWARD(ucal_add)
FORWARD(ucal_get)
FORWARD(ucal_getNow)
FORWARD(ucal_getTimeZoneDisplayName)
FORWARD(ucal_setDefaultTimeZone)
FORWARD(udat_open)
FORWARD(udat_close)
FORWARD(udat_format)
.section .note.GNU-stack,"",@progbits
