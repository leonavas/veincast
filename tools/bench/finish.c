/* Preloaded into both clients: waits for the card after each present, to see when the picture is really done. */
#define _GNU_SOURCE
#include <SDL3/SDL.h>
#include <SDL3/SDL_vulkan.h>
#include <dlfcn.h>
#include <stdint.h>
#include <stdio.h>
#include <time.h>

/* Of vulkan.h, which is not always installed. */
typedef void *(*Find)(VkInstance, const char *);
typedef void (*GetQueue)(void *, uint32_t, uint32_t, void **);
typedef int32_t (*WaitIdle)(void *);

static long long now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec * 1000000LL + t.tv_nsec / 1000;
}

bool SDL_RenderPresent(SDL_Renderer *renderer) {
    static bool (*present)(SDL_Renderer *);
    if (!present) present = (bool (*)(SDL_Renderer *))dlsym(RTLD_NEXT, "SDL_RenderPresent");
    bool ok = present(renderer);
    long long returned = now();
    SDL_PropertiesID p = SDL_GetRendererProperties(renderer);
    void *device = SDL_GetPointerProperty(p, SDL_PROP_RENDERER_VULKAN_DEVICE_POINTER, NULL);
    const char *how = "nothing";
    if (device) {
        Find find = (Find)SDL_Vulkan_GetVkGetInstanceProcAddr();
        VkInstance instance = SDL_GetPointerProperty(p, SDL_PROP_RENDERER_VULKAN_INSTANCE_POINTER, NULL);
        GetQueue get = (GetQueue)find(instance, "vkGetDeviceQueue");
        WaitIdle wait = (WaitIdle)find(instance, "vkQueueWaitIdle");
        void *queue;
        get(device, (uint32_t)SDL_GetNumberProperty(p, SDL_PROP_RENDERER_VULKAN_GRAPHICS_QUEUE_FAMILY_INDEX_NUMBER, 0), 0, &queue);
        wait(queue);
        how = "vulkan";
    } else if (SDL_GL_GetCurrentContext()) {
        void (*finish)(void) = (void (*)(void))SDL_GL_GetProcAddress("glFinish");
        finish();
        how = "opengl";
    }
    static bool told;
    if (!told) fprintf(stderr, "finish: %s\n", how);
    told = true;
    fprintf(stderr, "T G %lld 0 %lld\n", now(), returned);
    return ok;
}
