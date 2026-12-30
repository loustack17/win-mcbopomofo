// Linux stand-ins for the Windows functions used by the separate input modes.
#include <errno.h>
#include <iconv.h>
#include <stdint.h>
#include <unicode/utrans.h>
#undef utrans_openU
#undef utrans_close
#undef utrans_transUChars
#define REAL(name) U_ICU_ENTRY_POINT_RENAME(name)
UTransliterator* plain_openU(const UChar* a,int32_t b,UTransDirection c,const UChar* d,int32_t e,UParseError* f,UErrorCode* g) __asm__("utrans_openU");
void plain_close(UTransliterator* t) __asm__("utrans_close");
void plain_trans(const UTransliterator* t,UChar* x,int32_t* l,int32_t c,int32_t s,int32_t* m,UErrorCode* st) __asm__("utrans_transUChars");
UTransliterator* REAL(utrans_openU)(const UChar*,int32_t,UTransDirection,const UChar*,int32_t,UParseError*,UErrorCode*);
void REAL(utrans_close)(UTransliterator*);
void REAL(utrans_transUChars)(const UTransliterator*,UChar*,int32_t*,int32_t,int32_t,int32_t*,UErrorCode*);
UTransliterator* plain_openU(const UChar* a,int32_t b,UTransDirection c,const UChar* d,int32_t e,UParseError* f,UErrorCode* g){return REAL(utrans_openU)(a,b,c,d,e,f,g);}
void plain_close(UTransliterator* t){REAL(utrans_close)(t);}
void plain_trans(const UTransliterator* t,UChar* x,int32_t* l,int32_t c,int32_t s,int32_t* m,UErrorCode* st){REAL(utrans_transUChars)(t,x,l,c,s,m,st);}
int MultiByteToWideChar(unsigned cp, uint32_t flags, const char* in, int inlen, uint16_t* out, int outlen) {
  if (cp != 950) return 0;
  iconv_t c = iconv_open("UTF-16LE", "CP950");
  char* i = (char*)in; size_t il = (size_t)inlen; char* o = (char*)out; size_t ol = (size_t)outlen * 2;
  size_t r = iconv(c, &i, &il, &o, &ol); iconv_close(c);
  if (r == (size_t)-1) {
    unsigned lead = (unsigned char)in[0], trail = inlen == 2 ? (unsigned char)in[1] : 0;
    int column = trail >= 0x40 && trail <= 0x7E ? (int)trail - 0x40 : trail >= 0xA1 && trail <= 0xFE ? (int)trail - 0xA1 + 63 : -1;
    if (column < 0 || lead < 0x81 || lead > 0xA0) return 0;
    out[0] = (uint16_t)(lead < 0x8E ? 0xEEB8 + (lead - 0x81) * 157 + column : 0xE311 + (lead - 0x8E) * 157 + column);
    return 1;
  }
  return outlen - (int)(ol / 2);
}
