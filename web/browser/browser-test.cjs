const assert=require("node:assert/strict");
const {spawn}=require("node:child_process");
const {readFile}=require("node:fs/promises");
const {join}=require("node:path");
const {chromium}=require("playwright");
(async()=>{
 const production=process.argv.includes("--production");
 const base=production?"https://aneesh495.github.io/fivefold/":"http://127.0.0.1:9195/";
 const root=join(__dirname,"dist");
 const server=production?null:spawn("python3",["-m","http.server","9195","--bind","127.0.0.1","--directory",root],{stdio:"ignore"});
 const browser=await chromium.launch({headless:true});
 try{
   if(!production)for(let i=0;i<60;i++){try{if((await fetch(base)).ok)break;}catch{}await new Promise(r=>setTimeout(r,100));}
   if(production)for(const path of ["index.html","lab.js","worker.js","pkg/fivefold_browser_bg.wasm"]){
     const response=await fetch(base+path+"?rev="+Date.now());assert(response.ok,path);
     assert.deepEqual(Buffer.from(await response.arrayBuffer()),await readFile(join(root,path)));
   }
   const page=await browser.newPage({viewport:{width:1280,height:850}});
   const errors=[];page.on("pageerror",e=>errors.push(e.message));
   page.on("request",r=>{if(!r.url().startsWith(base)&&!r.url().startsWith("data:"))errors.push(r.url());});
   await page.goto(base);
   await page.waitForFunction(()=>document.getElementById("status").textContent==="Native engine ready.",undefined,{timeout:60000});
   const click=async(r,c)=>{await page.locator(`[data-coord="${r},${c}"]`).click();await page.waitForFunction(()=>document.getElementById("status").textContent==="Action accepted by native engine.");};
   for(let i=0;i<4;i++){await click(7,i);await click(8,i);}
   await page.locator("#candidates").click();
   await page.waitForFunction(()=>document.querySelector("#ranked").textContent.includes("immediate win"));
   await click(7,4);assert.equal(await page.locator("#outcome").textContent(),"black wins");
   await page.locator("#undo").click();
   await page.waitForFunction(()=>document.getElementById("status").textContent==="Previous state restored.");
   await page.locator("#inspect").check();
   await page.locator('[data-coord="7,0"]').click();
   await page.waitForFunction(()=>document.getElementById("explanation").textContent.includes("occupied"));
   await page.locator("#inspect").uncheck();
   await page.locator("#profile").selectOption("standard-swap2");
   await page.waitForFunction(()=>document.getElementById("phase").textContent.includes("Place Stone 1"));
   await click(7,7);await click(7,8);await click(8,8);
   assert.equal(await page.locator("#choices button").count(),3);
   await page.getByRole("button",{name:"take white"}).click();
   await page.waitForFunction(()=>document.getElementById("phase").textContent==="Normal Play");
   await page.locator("#spatial").click();
   await page.waitForFunction(()=>document.getElementById("spatial-result").textContent.includes("clusters"));
   await page.setViewportSize({width:390,height:844});const geometry=await page.evaluate(()=>({width:innerWidth,scroll:document.documentElement.scrollWidth,overflow:[...document.querySelectorAll("body *")].filter(e=>e.getBoundingClientRect().right>innerWidth+1).slice(0,8).map(e=>({tag:e.tagName,id:e.id,cls:String(e.className),right:Math.round(e.getBoundingClientRect().right)}))}));assert(geometry.scroll<=geometry.width,JSON.stringify(geometry));
   assert.deepEqual(errors,[]);
   console.log((production?"Production":"Local")+" browser: native WASM play, win, ranked candidate, undo, occupied inspection, Swap2, spatial and mobile.");
 }finally{await browser.close();server?.kill();}
})().catch(e=>{console.error(e);process.exitCode=1;});
