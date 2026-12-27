/* Isolated right-click prevention per Narotech Studio delivery standard */
document.addEventListener("contextmenu", function (event) {
  event.preventDefault();
});
