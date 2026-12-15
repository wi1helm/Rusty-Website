/* =========================================================
   profile_editor.js  (EDITOR entry point)
   Load with: <script type="module" src="/assets/js/pages/profile_editor.js">
   Module scripts are deferred, so the DOM is ready here.
========================================================= */

import { state } from "../profile/state.js";

import { initDialogs } from "../profile/dialogs.js";
import { initDisplayName } from "../profile/display_name.js";
import { initAbout } from "../profile/about.js";
import { initLinks } from "../profile/links.js";
import { initSave } from "../profile/save.js";
import { initImageUpload } from "../profile/image_upload.js";
import { initGraph } from "../profile/graph_editor.js";

initDialogs();
initDisplayName(state);
initAbout(state);
initLinks(state);
initSave(state);
initImageUpload();

initGraph(state);