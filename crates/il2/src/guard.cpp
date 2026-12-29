// The only C++ in the project: il2cpp throws managed exceptions as the C++ type Il2CppExceptionWrapper, and Rust can let
// them pass through its frames but not catch them. MSVC matches the type by its decorated name, so an equally named struct works.
// The unwinder unlinks and frees nothing of the il2cpp side: the exception object lives on the garbage collected heap.
struct Il2CppExceptionWrapper {
    void* ex;
    Il2CppExceptionWrapper(void* e) : ex(e) {}
};

extern "C" void* il2_guard(void (*body)(void*), void* ctx) {
    try {
        body(ctx);
        return nullptr;
    } catch (const Il2CppExceptionWrapper& e) {
        return e.ex ? e.ex : (void*)1;
    }
}

// Only for the unit test (dropped by the linker everywhere else).
extern "C" void il2_test_throw(void* e) { throw Il2CppExceptionWrapper(e); }
