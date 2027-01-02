# 只在高级构建启用。锁定的公共入口不能为一组现有 BLAS 发布新 TLAS。
# 在构建目录内补齐一个入口，所有使用方共用同一头文件和原有图的发布、回执、租约。
get_target_property(engine studio_renderer SOURCE_DIR)
set(graph "${engine}/src/gpu/graph")
set(root "${CMAKE_CURRENT_BINARY_DIR}/scene")
set(dst "${root}/gpu/graph")
file(MAKE_DIRECTORY "${dst}")
foreach(source RayScene.hpp RayScene.cpp Resources.cpp)
  set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${graph}/${source}")
endforeach()
function(mw_insert variable anchor replacement)
  string(REPLACE "${anchor}" "${replacement}" changed "${${variable}}")
  if(changed STREQUAL "${${variable}}")
    message(FATAL_ERROR "Review the ray scene composition extension for this version")
  endif()
  set(${variable} "${changed}" PARENT_SCOPE)
endfunction()

file(READ "${graph}/RayScene.hpp" header)
mw_insert(header "include \"Resources.hpp\"" "include \"gpu/graph/Resources.hpp\"")
mw_insert(header "    RayScene(const RayScene&)=delete;" [=[
    static std::unique_ptr<RayScene> compose(Graph&,Device&,Resources&,std::span<const View>,
        std::span<const VkAccelerationStructureInstanceKHR>,std::span<const uint32_t>,
        std::span<const uint32_t>,RayBudget);
    RayScene(const RayScene&)=delete;]=])
file(CONFIGURE OUTPUT "${dst}/RayScene.hpp" CONTENT "@header@" @ONLY)
file(READ "${graph}/RayScene.cpp" implementation)
mw_insert(implementation "    RayPublication publication;" "    std::vector<View> pages;\n    RayPublication publication;")
mw_insert(implementation "    graph.task(update?\"Update TLAS\"" [=[
    if(!s.pages.empty()) {
        std::vector<Binding> deps{transforms,{id,write,0},work};
        for(const auto& page:s.pages) deps.push_back({page.read(graph,p),Use::ReadAS});
        graph.task(update?"Refit shared TLAS":"Build shared TLAS",Kind::Build,deps,
            [scene=&s,scratch,update](VkCommandBuffer cmd){
                scene->record(cmd,{&scene->scene,1},scratch,update);
            });
    }else graph.task(update?"Update TLAS"]=])
string(APPEND implementation "\n#include \"composition.inc\"\n")
file(CONFIGURE OUTPUT "${dst}/RayScene.cpp" CONTENT "@implementation@" @ONLY)
# Resources.cpp 的相对 include 也必须解析到刚生成的同一头文件。
configure_file("${graph}/Resources.cpp" "${dst}/Resources.cpp" COPYONLY)
set_source_files_properties("${graph}/RayScene.cpp" "${graph}/Resources.cpp"
    TARGET_DIRECTORY studio_renderer PROPERTIES HEADER_FILE_ONLY ON)
target_sources(studio_renderer PRIVATE "${dst}/RayScene.cpp" "${dst}/Resources.cpp")
target_include_directories(studio_renderer BEFORE PUBLIC "${root}" PRIVATE "${graph}" "${CMAKE_CURRENT_LIST_DIR}")
target_include_directories(mw_native BEFORE PRIVATE "${root}" "${graph}")
target_compile_definitions(mw_native PRIVATE MW_SHARED_GEOMETRY=1)
