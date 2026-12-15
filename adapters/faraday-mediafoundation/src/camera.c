/*
 * Media Foundation capture for the Windows camera (docs/deps/cc.md).
 *
 * Two functions, both called from Rust (src/lib.rs, module ffi):
 *
 *   faraday_mf_list     calls `each` once for each video capture device,
 *                       with its friendly name and symbolic link (UTF-16,
 *                       lengths in code units); returns an HRESULT.
 *   faraday_mf_capture  opens the device whose symbolic link is `link`
 *                       (NUL-terminated), or the first one when `link` is
 *                       NULL, asks the source reader for NV12 at the native
 *                       size nearest 640 by 480, and calls `each` once for
 *                       each sample until it returns non-zero. Returns 0
 *                       when `each` asked to stop, a negative HRESULT when a
 *                       call failed, or the positive stream flags of the
 *                       sample that ended the stream.
 *
 * Media Foundation's libraries (mfplat.dll, mf.dll, mfreadwrite.dll) are
 * loaded here at run time from System32 only, so a Windows without them
 * (the N editions) starts and lists no camera. The GUIDs come from
 * mfuuid, a static library; COM from ole32.
 *
 * Nothing here keeps a frame: each buffer is locked, lent to `each`, and
 * unlocked when it returns; the Rust side copies it into a frame that
 * wipes on drop.
 */

#define COBJMACROS
#define WIN32_LEAN_AND_MEAN
/* Windows 8, the oldest the programs run on: the source reader's
 * advanced video processing is declared from it on. */
#ifndef _WIN32_WINNT
#define _WIN32_WINNT 0x0602
#endif
#ifndef WINVER
#define WINVER 0x0602
#endif
#include <windows.h>
#include <mfapi.h>
#include <mferror.h>
#include <mfidl.h>
#include <mfreadwrite.h>
#include <stdint.h>
#include <string.h>
#include <wchar.h>

typedef void (*faraday_mf_device)(void *ctx, const uint16_t *name, uint32_t name_len,
                                  const uint16_t *link, uint32_t link_len);
typedef int32_t (*faraday_mf_frame)(void *ctx, const uint8_t *luma, uint32_t luma_len,
                                    uint32_t width, uint32_t height, uint32_t stride,
                                    const uint8_t *chroma, uint32_t chroma_len);

/* The size asked for (docs/STARTER.md, section 8). */
#define WANT_WIDTH 640u
#define WANT_HEIGHT 480u

typedef HRESULT(WINAPI *startup_fn)(ULONG, DWORD);
typedef HRESULT(WINAPI *shutdown_fn)(void);
typedef HRESULT(WINAPI *create_attributes_fn)(IMFAttributes **, UINT32);
typedef HRESULT(WINAPI *create_media_type_fn)(IMFMediaType **);
typedef HRESULT(WINAPI *enum_device_sources_fn)(IMFAttributes *, IMFActivate ***, UINT32 *);
typedef HRESULT(WINAPI *create_source_reader_fn)(IMFMediaSource *, IMFAttributes *,
                                                 IMFSourceReader **);

/* Media Foundation's entry points, loaded from System32. */
struct mf {
    HMODULE plat, core, readwrite;
    startup_fn startup;
    shutdown_fn shutdown;
    create_attributes_fn create_attributes;
    create_media_type_fn create_media_type;
    enum_device_sources_fn enum_device_sources;
    create_source_reader_fn create_source_reader;
    int started, com;
};

static void mf_close(struct mf *mf)
{
    if (mf->started && mf->shutdown)
        mf->shutdown();
    if (mf->readwrite)
        FreeLibrary(mf->readwrite);
    if (mf->core)
        FreeLibrary(mf->core);
    if (mf->plat)
        FreeLibrary(mf->plat);
    if (mf->com)
        CoUninitialize();
    memset(mf, 0, sizeof *mf);
}

/* COM for this thread, the three libraries from System32 and MFStartup. */
static HRESULT mf_open(struct mf *mf)
{
    HRESULT hr;
    memset(mf, 0, sizeof *mf);
    hr = CoInitializeEx(NULL, COINIT_MULTITHREADED);
    if (SUCCEEDED(hr))
        mf->com = 1;
    else if (hr != RPC_E_CHANGED_MODE) /* a thread already in an apartment keeps it */
        return hr;
    mf->plat = LoadLibraryExW(L"mfplat.dll", NULL, LOAD_LIBRARY_SEARCH_SYSTEM32);
    mf->core = LoadLibraryExW(L"mf.dll", NULL, LOAD_LIBRARY_SEARCH_SYSTEM32);
    mf->readwrite = LoadLibraryExW(L"mfreadwrite.dll", NULL, LOAD_LIBRARY_SEARCH_SYSTEM32);
    if (!mf->plat || !mf->core || !mf->readwrite) {
        mf_close(mf);
        return HRESULT_FROM_WIN32(ERROR_DEVICE_NOT_CONNECTED);
    }
    mf->startup = (startup_fn)(void (*)(void))GetProcAddress(mf->plat, "MFStartup");
    mf->shutdown = (shutdown_fn)(void (*)(void))GetProcAddress(mf->plat, "MFShutdown");
    mf->create_attributes =
        (create_attributes_fn)(void (*)(void))GetProcAddress(mf->plat, "MFCreateAttributes");
    mf->create_media_type =
        (create_media_type_fn)(void (*)(void))GetProcAddress(mf->plat, "MFCreateMediaType");
    mf->enum_device_sources =
        (enum_device_sources_fn)(void (*)(void))GetProcAddress(mf->core, "MFEnumDeviceSources");
    mf->create_source_reader = (create_source_reader_fn)(void (*)(void))GetProcAddress(
        mf->readwrite, "MFCreateSourceReaderFromMediaSource");
    if (!mf->startup || !mf->shutdown || !mf->create_attributes || !mf->create_media_type ||
        !mf->enum_device_sources || !mf->create_source_reader) {
        mf_close(mf);
        return HRESULT_FROM_WIN32(ERROR_DEVICE_NOT_CONNECTED);
    }
    hr = mf->startup(MF_VERSION, MFSTARTUP_LITE);
    if (FAILED(hr)) {
        mf_close(mf);
        return hr;
    }
    mf->started = 1;
    return S_OK;
}

/* The video capture devices, in Windows' order. */
static HRESULT mf_devices(struct mf *mf, IMFActivate ***devices, UINT32 *count)
{
    IMFAttributes *attrs = NULL;
    HRESULT hr = mf->create_attributes(&attrs, 1);
    if (SUCCEEDED(hr))
        hr = IMFAttributes_SetGUID(attrs, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
                                   &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID);
    if (SUCCEEDED(hr))
        hr = mf->enum_device_sources(attrs, devices, count);
    if (attrs)
        IMFAttributes_Release(attrs);
    return hr;
}

static void release_devices(IMFActivate **devices, UINT32 count)
{
    UINT32 i;
    for (i = 0; i < count; i++)
        if (devices[i])
            IMFActivate_Release(devices[i]);
    CoTaskMemFree(devices);
}

int32_t faraday_mf_list(faraday_mf_device each, void *ctx)
{
    struct mf mf;
    IMFActivate **devices = NULL;
    UINT32 count = 0, i;
    HRESULT hr = mf_open(&mf);
    if (FAILED(hr))
        return hr;
    hr = mf_devices(&mf, &devices, &count);
    if (SUCCEEDED(hr)) {
        for (i = 0; i < count; i++) {
            WCHAR *name = NULL, *link = NULL;
            UINT32 name_len = 0, link_len = 0;
            if (SUCCEEDED(IMFActivate_GetAllocatedString(
                    devices[i], &MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME, &name, &name_len)) &&
                SUCCEEDED(IMFActivate_GetAllocatedString(
                    devices[i], &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK, &link,
                    &link_len)))
                each(ctx, (const uint16_t *)name, name_len, (const uint16_t *)link, link_len);
            CoTaskMemFree(name);
            CoTaskMemFree(link);
        }
        release_devices(devices, count);
    }
    mf_close(&mf);
    return hr;
}

/* The device of `link`, or the first; activated as a media source. */
static HRESULT open_source(struct mf *mf, const uint16_t *link, IMFActivate **chosen,
                           IMFMediaSource **source)
{
    IMFActivate **devices = NULL;
    UINT32 count = 0, i;
    HRESULT hr = mf_devices(mf, &devices, &count);
    if (FAILED(hr))
        return hr;
    *chosen = NULL;
    for (i = 0; i < count && !*chosen; i++) {
        WCHAR *own = NULL;
        UINT32 own_len = 0;
        if (!link) {
            *chosen = devices[i];
        } else if (SUCCEEDED(IMFActivate_GetAllocatedString(
                       devices[i], &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK, &own,
                       &own_len))) {
            if (wcscmp(own, (const WCHAR *)link) == 0)
                *chosen = devices[i];
            CoTaskMemFree(own);
        }
    }
    if (*chosen)
        IMFActivate_AddRef(*chosen);
    release_devices(devices, count);
    if (!*chosen)
        return HRESULT_FROM_WIN32(count == 0 ? ERROR_DEVICE_NOT_CONNECTED : ERROR_NOT_FOUND);
    /* E_ACCESSDENIED here is Windows' camera privacy setting. */
    return IMFActivate_ActivateObject(*chosen, &IID_IMFMediaSource, (void **)source);
}

/* How far a native size is from the one asked for: one wider than asked
 * counts double, so a smaller size is taken over a much larger one. */
static UINT64 distance(UINT32 w, UINT32 h)
{
    UINT64 dw = w > WANT_WIDTH ? 2ull * (w - WANT_WIDTH) : (UINT64)(WANT_WIDTH - w);
    UINT64 dh = h > WANT_HEIGHT ? 2ull * (h - WANT_HEIGHT) : (UINT64)(WANT_HEIGHT - h);
    return dw + dh;
}

/* Chooses the native type nearest 640 by 480, then asks for NV12 at its size. */
static HRESULT choose_format(struct mf *mf, IMFSourceReader *reader)
{
    const DWORD stream = (DWORD)MF_SOURCE_READER_FIRST_VIDEO_STREAM;
    IMFMediaType *native = NULL, *best = NULL, *nv12 = NULL;
    UINT64 best_distance = ~0ull, size = 0;
    DWORD i;
    HRESULT hr;
    for (i = 0; SUCCEEDED(IMFSourceReader_GetNativeMediaType(reader, stream, i, &native)); i++) {
        if (SUCCEEDED(IMFMediaType_GetUINT64(native, &MF_MT_FRAME_SIZE, &size))) {
            UINT64 d = distance((UINT32)(size >> 32), (UINT32)size);
            if (d < best_distance) {
                best_distance = d;
                if (best)
                    IMFMediaType_Release(best);
                best = native;
                IMFMediaType_AddRef(best);
            }
        }
        IMFMediaType_Release(native);
        native = NULL;
    }
    if (!best)
        return MF_E_INVALIDMEDIATYPE;
    hr = IMFSourceReader_SetCurrentMediaType(reader, stream, NULL, best);
    if (SUCCEEDED(hr))
        hr = IMFMediaType_GetUINT64(best, &MF_MT_FRAME_SIZE, &size);
    IMFMediaType_Release(best);
    if (SUCCEEDED(hr))
        hr = mf->create_media_type(&nv12);
    if (SUCCEEDED(hr))
        hr = IMFMediaType_SetGUID(nv12, &MF_MT_MAJOR_TYPE, &MFMediaType_Video);
    if (SUCCEEDED(hr))
        hr = IMFMediaType_SetGUID(nv12, &MF_MT_SUBTYPE, &MFVideoFormat_NV12);
    if (SUCCEEDED(hr))
        hr = IMFMediaType_SetUINT64(nv12, &MF_MT_FRAME_SIZE, size);
    /* The reader's video processing converts what the camera gives
     * (YUY2, Motion JPEG) to NV12. */
    if (SUCCEEDED(hr))
        hr = IMFSourceReader_SetCurrentMediaType(reader, stream, NULL, nv12);
    if (nv12)
        IMFMediaType_Release(nv12);
    return hr;
}

/* The current output's size and the stride of its rows. */
static HRESULT current_size(IMFSourceReader *reader, UINT32 *width, UINT32 *height,
                            UINT32 *stride)
{
    IMFMediaType *type = NULL;
    UINT64 size = 0;
    UINT32 own = 0;
    HRESULT hr = IMFSourceReader_GetCurrentMediaType(
        reader, (DWORD)MF_SOURCE_READER_FIRST_VIDEO_STREAM, &type);
    if (SUCCEEDED(hr))
        hr = IMFMediaType_GetUINT64(type, &MF_MT_FRAME_SIZE, &size);
    if (SUCCEEDED(hr)) {
        *width = (UINT32)(size >> 32);
        *height = (UINT32)size;
        /* A stride the type does not state is the width: NV12 rows of one
         * byte a pixel, top down. */
        if (FAILED(IMFMediaType_GetUINT32(type, &MF_MT_DEFAULT_STRIDE, &own)) ||
            (INT32)own <= 0)
            own = *width;
        *stride = own;
    }
    if (type)
        IMFMediaType_Release(type);
    return hr;
}

/* Lends one sample's planes to `each`; returns what `each` returned. */
static int32_t lend(IMFSample *sample, UINT32 width, UINT32 height, UINT32 stride,
                    faraday_mf_frame each, void *ctx)
{
    IMFMediaBuffer *buffer = NULL;
    IMF2DBuffer *flat = NULL;
    BYTE *data = NULL;
    LONG pitch = 0;
    DWORD length = 0;
    int32_t stop = 0;
    if (FAILED(IMFSample_ConvertToContiguousBuffer(sample, &buffer)))
        return 0;
    if (SUCCEEDED(IMFMediaBuffer_QueryInterface(buffer, &IID_IMF2DBuffer, (void **)&flat))) {
        if (SUCCEEDED(IMF2DBuffer_Lock2D(flat, &data, &pitch))) {
            if (pitch > 0) {
                UINT64 luma = (UINT64)pitch * height;
                stop = each(ctx, data, (uint32_t)luma, width, height, (uint32_t)pitch,
                            data + luma, (uint32_t)(luma / 2));
            }
            IMF2DBuffer_Unlock2D(flat);
        }
        IMF2DBuffer_Release(flat);
    } else if (SUCCEEDED(IMFMediaBuffer_Lock(buffer, &data, NULL, &length))) {
        UINT64 luma = (UINT64)stride * height;
        if (luma <= length) {
            UINT64 rest = length - luma;
            stop = each(ctx, data, (uint32_t)luma, width, height, stride,
                        rest ? data + luma : NULL, (uint32_t)rest);
        }
        IMFMediaBuffer_Unlock(buffer);
    }
    IMFMediaBuffer_Release(buffer);
    return stop;
}

int32_t faraday_mf_capture(const uint16_t *link, faraday_mf_frame each, void *ctx)
{
    struct mf mf;
    IMFActivate *chosen = NULL;
    IMFMediaSource *source = NULL;
    IMFAttributes *attrs = NULL;
    IMFSourceReader *reader = NULL;
    UINT32 width = 0, height = 0, stride = 0;
    int32_t end = 0;
    HRESULT hr = mf_open(&mf);
    if (FAILED(hr))
        return hr;
    hr = open_source(&mf, link, &chosen, &source);
    if (SUCCEEDED(hr))
        hr = mf.create_attributes(&attrs, 1);
    if (SUCCEEDED(hr))
        hr = IMFAttributes_SetUINT32(attrs, &MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING,
                                     TRUE);
    if (SUCCEEDED(hr))
        hr = mf.create_source_reader(source, attrs, &reader);
    if (SUCCEEDED(hr))
        hr = choose_format(&mf, reader);
    if (SUCCEEDED(hr))
        hr = current_size(reader, &width, &height, &stride);
    while (SUCCEEDED(hr)) {
        DWORD index = 0, flags = 0;
        LONGLONG at = 0;
        IMFSample *sample = NULL;
        hr = IMFSourceReader_ReadSample(reader, (DWORD)MF_SOURCE_READER_FIRST_VIDEO_STREAM, 0,
                                        &index, &flags, &at, &sample);
        if (FAILED(hr))
            break;
        if (flags & (MF_SOURCE_READERF_ERROR | MF_SOURCE_READERF_ENDOFSTREAM)) {
            if (sample)
                IMFSample_Release(sample);
            end = (int32_t)(flags & 0x7fffffff);
            break;
        }
        if (flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED)
            hr = current_size(reader, &width, &height, &stride);
        if (sample) {
            int32_t stop = SUCCEEDED(hr) ? lend(sample, width, height, stride, each, ctx) : 0;
            IMFSample_Release(sample);
            if (stop)
                break;
        } else if (each(ctx, NULL, 0, 0, 0, 0, NULL, 0)) {
            /* A sample with no picture (a stream tick): the stop is still heard. */
            break;
        }
    }
    if (FAILED(hr))
        end = hr;
    if (reader)
        IMFSourceReader_Release(reader);
    if (attrs)
        IMFAttributes_Release(attrs);
    if (source) {
        IMFMediaSource_Shutdown(source);
        IMFMediaSource_Release(source);
    }
    if (chosen) {
        IMFActivate_ShutdownObject(chosen);
        IMFActivate_Release(chosen);
    }
    mf_close(&mf);
    return end;
}
